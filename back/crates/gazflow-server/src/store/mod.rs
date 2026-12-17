//! SQLite storage for published v2 study runs.

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

mod access;
pub(crate) use access::{
    AUDIT_PAGE_SIZE, ApprovalResult, AuditEvent, ConnectorActor, ConnectorOperation, IngestProof,
    RunReview, build_revision,
};
mod backup;
pub use backup::{BackupManifest, backup_database, restore_database};
mod jobs;
pub(crate) use jobs::Claim;
mod network_revisions;
pub(crate) use network_revisions::{NetworkRevision, NetworkRevisionData, NetworkSnapshot};

const BASE_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS v2_runs (
    id           TEXT PRIMARY KEY NOT NULL,
    network_id   TEXT NOT NULL,
    study_kind   TEXT NOT NULL,
    result_json  TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS v2_store_migrations (
    version INTEGER PRIMARY KEY NOT NULL
);
";

const STUDY_ARCHIVE_MIGRATION: &str = "
CREATE TABLE v2_study_archives (
    run_id      TEXT PRIMARY KEY NOT NULL REFERENCES v2_runs(id) ON DELETE CASCADE,
    archive_zip BLOB NOT NULL
);
";

pub(crate) struct V2RunRecord {
    pub id: String,
    pub network_id: String,
    pub study_kind: String,
    pub result_json: String,
}

pub(crate) struct StudyMatchArchive {
    pub archive: Option<Vec<u8>>,
    pub network_sha256: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct V2RunSummary {
    pub run_id: String,
    pub network_id: String,
    pub kind: String,
    pub status: String,
    pub model_version: String,
}

/// Dépôt SQLite partagé. Cloneable (l'`Arc<Mutex>` est partagé).
#[derive(Clone)]
pub struct ScenarioRepo {
    conn: Arc<Mutex<Connection>>,
}

fn migration_version(conn: &Connection) -> Result<Option<i64>> {
    let (min, max, count): (Option<i64>, Option<i64>, i64) = conn.query_row(
        "SELECT min(version), max(version), count(*) FROM v2_store_migrations",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    if let Some(version) = max {
        anyhow::ensure!(
            min == Some(1) && count == version && version <= 5,
            "historique de migrations SQLite inconnu ou incomplet, version {version}"
        );
    }
    Ok(max)
}

impl ScenarioRepo {
    /// Ouvre (ou crée) la base à `path`. Si `path` est `None`, utilise un DB en mémoire
    /// (utile pour les tests).
    pub fn open(path: Option<&Path>) -> Result<Self> {
        let mut conn = match path {
            Some(p) => {
                if let Some(parent) = p.parent() {
                    if !parent.as_os_str().is_empty() {
                        std::fs::create_dir_all(parent).ok();
                    }
                }
                Connection::open(p).with_context(|| format!("ouverture DB {p:?}"))?
            }
            None => Connection::open_in_memory()?,
        };
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        Self::migrate(&mut conn).context("migration du schéma SQLite")?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn migrate(conn: &mut Connection) -> Result<()> {
        let transaction = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute_batch(BASE_SCHEMA)?;
        let version = migration_version(&transaction)?;
        if version.is_none() {
            transaction.execute_batch(STUDY_ARCHIVE_MIGRATION)?;
            transaction.execute("INSERT INTO v2_store_migrations (version) VALUES (1)", [])?;
        }
        if version.unwrap_or(0) < 2 {
            transaction.execute_batch(network_revisions::MIGRATION)?;
            transaction.execute("INSERT INTO v2_store_migrations (version) VALUES (2)", [])?;
        }
        if version.unwrap_or(0) < 3 {
            transaction.execute_batch(jobs::MIGRATION)?;
            transaction.execute("INSERT INTO v2_store_migrations (version) VALUES (3)", [])?;
        }
        if version.unwrap_or(0) < 4 {
            transaction.execute_batch(access::MIGRATION)?;
            transaction.execute("INSERT INTO v2_store_migrations (version) VALUES (4)", [])?;
        }
        if version.unwrap_or(0) < 5 {
            transaction.execute_batch(access::CONNECTOR_MIGRATION)?;
            transaction.execute("INSERT INTO v2_store_migrations (version) VALUES (5)", [])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn insert_v2_run(&self, run: &V2RunRecord) -> Result<()> {
        let conn = self.conn.lock().expect("db lock");
        Self::write_run(&conn, run)
    }

    fn write_run(conn: &Connection, run: &V2RunRecord) -> Result<()> {
        conn.execute(
            "INSERT INTO v2_runs (id, network_id, study_kind, result_json) VALUES (?1, ?2, ?3, ?4)",
            params![run.id, run.network_id, run.study_kind, run.result_json],
        )?;
        Ok(())
    }

    pub(crate) fn insert_v2_study(&self, run: &V2RunRecord, archive_zip: &[u8]) -> Result<()> {
        let mut conn = self.conn.lock().expect("db lock");
        let transaction = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        Self::write_run(&transaction, run)?;
        transaction.execute(
            "INSERT INTO v2_study_archives (run_id, archive_zip) VALUES (?1, ?2)",
            params![run.id, archive_zip],
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub(crate) fn v2_study_archive(&self, run_id: &str) -> Result<Option<Vec<u8>>> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn
            .query_row(
                "SELECT archive_zip FROM v2_study_archives WHERE run_id = ?1",
                [run_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Fetch only a bounded archive and the linked run's network fingerprint.
    pub(crate) fn v2_study_match_archive(
        &self,
        run_id: &str,
        max_zip_bytes: usize,
        max_result_bytes: usize,
    ) -> Result<Option<StudyMatchArchive>> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn
            .query_row(
                "SELECT CASE WHEN length(a.archive_zip) <= ?2 AND length(CAST(r.result_json AS BLOB)) <= ?3
                             THEN a.archive_zip END,
                        CASE WHEN length(CAST(r.result_json AS BLOB)) <= ?3
                             THEN json_extract(r.result_json, '$.model_stamp.network_sha256') END
                 FROM v2_study_archives AS a JOIN v2_runs AS r ON r.id = a.run_id
                 WHERE a.run_id = ?1 AND r.study_kind = 'transient'",
                params![run_id, max_zip_bytes as i64, max_result_bytes as i64],
                |row| Ok(StudyMatchArchive { archive: row.get(0)?, network_sha256: row.get(1)? }),
            )
            .optional()?)
    }

    /// The first archived run owns the original snapshot of a replay network.
    pub(crate) fn v2_replayed_network_archive(
        &self,
        network_id: &str,
    ) -> Result<Option<(Vec<u8>, Option<String>)>> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn
            .query_row(
                "SELECT a.archive_zip,
                        json_extract(r.result_json, '$.model_stamp.network_sha256')
                 FROM v2_runs AS r
                 JOIN v2_study_archives AS a ON a.run_id = r.id
                 WHERE r.network_id = ?1 AND r.study_kind = 'transient'
                 ORDER BY r.rowid ASC LIMIT 1",
                [network_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    pub(crate) fn v2_run(&self, id: &str) -> Result<Option<V2RunRecord>> {
        let conn = self.conn.lock().expect("db lock");
        Ok(conn
            .query_row(
                "SELECT id, network_id, study_kind, result_json FROM v2_runs WHERE id = ?1",
                [id],
                |row| {
                    Ok(V2RunRecord {
                        id: row.get(0)?,
                        network_id: row.get(1)?,
                        study_kind: row.get(2)?,
                        result_json: row.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    pub(crate) fn list_v2_runs(&self) -> Result<Vec<V2RunSummary>> {
        let conn = self.conn.lock().expect("db lock");
        let mut stmt = conn.prepare(
            "SELECT id, network_id, study_kind, json_extract(result_json, '$.status'),
                    json_extract(result_json, '$.model_stamp.version')
             FROM v2_runs ORDER BY rowid DESC LIMIT 100",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(V2RunSummary {
                run_id: row.get(0)?,
                network_id: row.get(1)?,
                kind: row.get(2)?,
                status: row.get(3)?,
                model_version: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_archive_insert_rolls_back_the_result() {
        let repo = ScenarioRepo::open(None).unwrap();
        repo.conn
            .lock()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER reject_archive BEFORE INSERT ON v2_study_archives
                 BEGIN SELECT RAISE(ABORT, 'archive indisponible'); END;",
            )
            .unwrap();
        let run = V2RunRecord {
            id: "run".to_owned(),
            network_id: "network".to_owned(),
            study_kind: "transient".to_owned(),
            result_json: "{}".to_owned(),
        };
        assert!(repo.insert_v2_study(&run, b"archive").is_err());
        assert!(repo.v2_run("run").unwrap().is_none());
        assert!(repo.v2_study_archive("run").unwrap().is_none());
    }
}
