//! Durable typed network snapshots and compare-and-swap updates.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use serde::Serialize;

use super::ScenarioRepo;

pub(super) const MIGRATION: &str = "
CREATE TABLE v2_network_revisions (
    revision_id         INTEGER PRIMARY KEY,
    network_id          TEXT NOT NULL,
    parent_revision_id  INTEGER,
    network_sha256      TEXT NOT NULL,
    network_json        TEXT NOT NULL,
    source              TEXT NOT NULL CHECK (source IN ('baseline', 'import', 'edit')),
    recorded_at_utc     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    import_metadata     TEXT,
    UNIQUE (network_id, revision_id),
    FOREIGN KEY (network_id, parent_revision_id)
        REFERENCES v2_network_revisions(network_id, revision_id)
);
CREATE TABLE v2_network_heads (
    network_id   TEXT PRIMARY KEY NOT NULL,
    revision_id  INTEGER NOT NULL,
    FOREIGN KEY (network_id, revision_id)
        REFERENCES v2_network_revisions(network_id, revision_id)
);
CREATE TABLE v2_network_nominations (
    network_id      TEXT NOT NULL REFERENCES v2_network_heads(network_id),
    nomination_id   TEXT NOT NULL,
    nomination_json TEXT NOT NULL,
    PRIMARY KEY (network_id, nomination_id)
);
";

pub(crate) const NETWORK_REVISION_PAGE_SIZE: usize = 100;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct NetworkRevision {
    pub revision_id: i64,
    pub parent_revision_id: Option<i64>,
    pub network_sha256: String,
    pub source: String,
    pub recorded_at_utc: String,
}

pub(crate) struct NetworkRevisionData {
    pub revision: NetworkRevision,
    pub network_json: String,
    pub import_metadata: Option<String>,
}

pub(crate) struct NetworkRevisionPage {
    pub current_revision_id: Option<i64>,
    pub revisions: Vec<NetworkRevision>,
    pub next_before_revision_id: Option<i64>,
}

pub(crate) struct NetworkSnapshot<'a> {
    pub sha256: &'a str,
    pub json: &'a str,
}

const HEAD: &str = "
SELECT r.revision_id, r.parent_revision_id, r.network_sha256, r.source, r.recorded_at_utc
FROM v2_network_heads AS h
JOIN v2_network_revisions AS r
  ON r.network_id = h.network_id AND r.revision_id = h.revision_id
WHERE h.network_id = ?1";

fn metadata(row: &Row<'_>) -> rusqlite::Result<NetworkRevision> {
    Ok(NetworkRevision {
        revision_id: row.get(0)?,
        parent_revision_id: row.get(1)?,
        network_sha256: row.get(2)?,
        source: row.get(3)?,
        recorded_at_utc: row.get(4)?,
    })
}

fn revision_data(row: &Row<'_>) -> rusqlite::Result<NetworkRevisionData> {
    Ok(NetworkRevisionData {
        revision: metadata(row)?,
        network_json: row.get(5)?,
        import_metadata: row.get(6)?,
    })
}

fn head(conn: &Connection, network_id: &str) -> rusqlite::Result<Option<NetworkRevision>> {
    conn.query_row(HEAD, [network_id], metadata).optional()
}

fn write_revision(
    conn: &Connection,
    id: &str,
    parent: Option<i64>,
    snapshot: &NetworkSnapshot<'_>,
    source: &str,
    import_metadata: Option<&str>,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO v2_network_revisions
         (network_id, parent_revision_id, network_sha256, network_json, source, import_metadata)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            id,
            parent,
            snapshot.sha256,
            snapshot.json,
            source,
            import_metadata
        ],
    )?;
    let revision_id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO v2_network_heads (network_id, revision_id) VALUES (?1, ?2)
         ON CONFLICT(network_id) DO UPDATE SET revision_id = excluded.revision_id",
        params![id, revision_id],
    )?;
    Ok(revision_id)
}

impl ScenarioRepo {
    pub(crate) fn import_network(
        &self,
        snapshot: &NetworkSnapshot<'_>,
        metadata_json: &str,
        nomination: Option<(&str, &str)>,
    ) -> Result<String> {
        let mut conn = self.conn.lock().expect("db lock");
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Keep the content-derived catalog IDs. Reimporting an edited ID must
        // never replace its head with the original import.
        let base_id = format!("import-{}", snapshot.sha256);
        let mut id = base_id.clone();
        let mut suffix = 1;
        let parent = loop {
            let current = head(&tx, &id)?;
            if current
                .as_ref()
                .is_none_or(|current| current.network_sha256 == snapshot.sha256)
            {
                break current;
            }
            id = format!("{base_id}-{suffix}");
            suffix += 1;
        };
        let matching_import = if let Some(parent) = &parent {
            tx.query_row(
                "SELECT coalesce(import_metadata = ?2, 0)
                 FROM v2_network_revisions WHERE revision_id = ?1",
                params![parent.revision_id, metadata_json],
                |row| row.get::<_, bool>(0),
            )?
        } else {
            false
        };
        if !matching_import {
            write_revision(
                &tx,
                &id,
                parent.map(|revision| revision.revision_id),
                snapshot,
                "import",
                Some(metadata_json),
            )?;
        }
        if let Some((nomination_id, json)) = nomination {
            tx.execute(
                "INSERT INTO v2_network_nominations (network_id, nomination_id, nomination_json)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(network_id, nomination_id) DO UPDATE
                 SET nomination_json = excluded.nomination_json",
                params![id, nomination_id, json],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// The caller obtained the baseline from the installed catalogue or a replay
    /// if no durable revision existed. Validate the actual head under the write lock.
    pub(crate) fn replace_network(
        &self,
        id: &str,
        expected_sha256: &str,
        baseline: &NetworkSnapshot<'_>,
        next: &NetworkSnapshot<'_>,
    ) -> Result<bool> {
        let mut conn = self.conn.lock().expect("db lock");
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current = head(&tx, id)?;
        let current_sha256 = current
            .as_ref()
            .map_or(baseline.sha256, |r| r.network_sha256.as_str());
        if current_sha256 != expected_sha256 {
            return Ok(false);
        }
        let parent = match current {
            Some(current) => current.revision_id,
            None => write_revision(&tx, id, None, baseline, "baseline", None)?,
        };
        if next.sha256 != expected_sha256 {
            write_revision(&tx, id, Some(parent), next, "edit", None)?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub(crate) fn network_ids(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().expect("db lock");
        let mut query =
            conn.prepare("SELECT network_id FROM v2_network_heads ORDER BY network_id")?;
        Ok(query
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn network_head(&self, id: &str) -> Result<Option<NetworkRevisionData>> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn
            .query_row(
                "SELECT r.revision_id, r.parent_revision_id, r.network_sha256, r.source,
                    r.recorded_at_utc, r.network_json, r.import_metadata
             FROM v2_network_heads AS h
             JOIN v2_network_revisions AS r
               ON r.network_id = h.network_id AND r.revision_id = h.revision_id
             WHERE h.network_id = ?1",
                [id],
                revision_data,
            )
            .optional()?)
    }

    pub(crate) fn network_revisions(
        &self,
        id: &str,
        before: Option<i64>,
    ) -> Result<NetworkRevisionPage> {
        let mut conn = self.conn.lock().expect("db lock");
        let tx = conn.transaction()?;
        let current_revision_id = head(&tx, id)?.map(|current| current.revision_id);
        let mut revisions = {
            let mut query = tx.prepare(
                "SELECT revision_id, parent_revision_id, network_sha256, source, recorded_at_utc
                 FROM v2_network_revisions
                 WHERE network_id = ?1 AND revision_id < ?2
                 ORDER BY revision_id DESC LIMIT ?3",
            )?;
            query
                .query_map(
                    params![
                        id,
                        before.unwrap_or(i64::MAX),
                        NETWORK_REVISION_PAGE_SIZE + 1
                    ],
                    metadata,
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?
        };
        let next_before_revision_id = if revisions.len() > NETWORK_REVISION_PAGE_SIZE {
            revisions.pop();
            revisions.last().map(|revision| revision.revision_id)
        } else {
            None
        };
        tx.commit()?;
        Ok(NetworkRevisionPage {
            current_revision_id,
            revisions,
            next_before_revision_id,
        })
    }

    pub(crate) fn network_revision(
        &self,
        id: &str,
        revision_id: i64,
    ) -> Result<Option<NetworkRevisionData>> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn
            .query_row(
                "SELECT revision_id, parent_revision_id, network_sha256, source,
                    recorded_at_utc, network_json, import_metadata
             FROM v2_network_revisions WHERE network_id = ?1 AND revision_id = ?2",
                params![id, revision_id],
                revision_data,
            )
            .optional()?)
    }

    pub(crate) fn network_nomination_ids(&self, id: &str) -> Result<Vec<String>> {
        let conn = self.conn.lock().expect("db lock");
        let mut query = conn.prepare(
            "SELECT nomination_id FROM v2_network_nominations WHERE network_id = ?1 ORDER BY nomination_id",
        )?;
        Ok(query
            .query_map([id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    #[cfg(feature = "nlp-ipopt")]
    pub(crate) fn network_nomination(
        &self,
        network_id: &str,
        nomination_id: &str,
    ) -> Result<Option<String>> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn
            .query_row(
                "SELECT nomination_json FROM v2_network_nominations
             WHERE network_id = ?1 AND nomination_id = ?2",
                params![network_id, nomination_id],
                |row| row.get(0),
            )
            .optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{BASE_SCHEMA, STUDY_ARCHIVE_MIGRATION};

    #[test]
    fn migration_preserves_the_previous_study_archive() {
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("v1.db");
        let old = Connection::open(&db).unwrap();
        old.execute_batch(BASE_SCHEMA).unwrap();
        old.execute_batch(STUDY_ARCHIVE_MIGRATION).unwrap();
        old.execute_batch(
            "INSERT INTO v2_store_migrations VALUES (1);
             INSERT INTO v2_runs VALUES ('study-1', 'network', 'transient', '{}');
             INSERT INTO v2_study_archives VALUES ('study-1', X'010203');",
        )
        .unwrap();
        drop(old);
        let repo = ScenarioRepo::open(Some(&db)).unwrap();
        assert_eq!(
            repo.v2_study_archive("study-1").unwrap(),
            Some(vec![1, 2, 3])
        );
        assert!(repo.network_ids().unwrap().is_empty());
        drop(repo);
        let repo = ScenarioRepo::open(Some(&db)).unwrap();
        assert_eq!(
            repo.v2_study_archive("study-1").unwrap(),
            Some(vec![1, 2, 3])
        );
    }

    #[test]
    fn import_rolls_back_document_and_head_if_nomination_write_fails() {
        let repo = ScenarioRepo::open(None).unwrap();
        repo.conn
            .lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER reject_nomination BEFORE INSERT ON v2_network_nominations
                 BEGIN SELECT RAISE(ABORT, 'rejected nomination'); END;",
            )
            .unwrap();
        let snapshot = NetworkSnapshot {
            sha256: "hash",
            json: "{}",
        };
        assert!(
            repo.import_network(&snapshot, "{}", Some(("nom", "{}")))
                .is_err()
        );
        assert!(repo.network_ids().unwrap().is_empty());
        assert!(
            repo.network_revisions("import-hash", None)
                .unwrap()
                .revisions
                .is_empty()
        );
    }

    #[test]
    fn history_pages_are_disjoint_and_keep_the_current_head() {
        let repo = ScenarioRepo::open(None).unwrap();
        let snapshot = NetworkSnapshot {
            sha256: "hash",
            json: "{}",
        };
        for occurrence in 0..=NETWORK_REVISION_PAGE_SIZE {
            repo.import_network(&snapshot, &occurrence.to_string(), None)
                .unwrap();
        }
        let first = repo.network_revisions("import-hash", None).unwrap();
        assert_eq!(first.revisions.len(), NETWORK_REVISION_PAGE_SIZE);
        let before = first.next_before_revision_id.unwrap();
        let second = repo.network_revisions("import-hash", Some(before)).unwrap();
        assert_eq!(second.current_revision_id, first.current_revision_id);
        assert!(second.next_before_revision_id.is_none());
        assert_eq!(second.revisions.len(), 1);
        assert_eq!(second.revisions[0].revision_id + 1, before);
    }
}
