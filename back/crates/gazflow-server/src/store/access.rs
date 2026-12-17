//! Durable access audit and immutable run approvals.

use anyhow::{Result, ensure};
use axum::http::StatusCode;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{ScenarioRepo, V2RunRecord};

pub(super) const MIGRATION: &str = "
CREATE TABLE v2_access_policy (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    protected INTEGER NOT NULL CHECK (protected IN (0,1))
);
INSERT INTO v2_access_policy (singleton, protected) VALUES (1, 0);
CREATE TABLE v2_access_audit (
    id              INTEGER PRIMARY KEY,
    started_at_utc  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    finished_at_utc TEXT,
    actor           TEXT,
    role            TEXT,
    method          TEXT NOT NULL,
    route           TEXT NOT NULL,
    http_status     INTEGER,
    server_version  TEXT NOT NULL,
    build_revision  TEXT,
    CHECK ((actor IS NULL) = (role IS NULL)),
    CHECK ((http_status IS NULL) = (finished_at_utc IS NULL))
);
CREATE TABLE v2_run_approvals (
    run_id           TEXT NOT NULL REFERENCES v2_runs(id),
    revision_sha256  TEXT NOT NULL,
    actor            TEXT NOT NULL,
    approved_at_utc  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    audit_id         INTEGER NOT NULL UNIQUE REFERENCES v2_access_audit(id),
    PRIMARY KEY (run_id, revision_sha256)
);
";

pub(crate) const AUDIT_PAGE_SIZE: usize = 100;

#[derive(Serialize)]
pub(crate) struct AuditEvent {
    pub id: i64,
    pub started_at_utc: String,
    pub finished_at_utc: Option<String>,
    pub actor: Option<String>,
    pub role: Option<String>,
    pub method: String,
    pub route: String,
    pub http_status: Option<u16>,
    pub server_version: String,
    pub build_revision: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct RunReview {
    pub run_id: String,
    pub revision_sha256: String,
    pub approval: Option<Approval>,
}

#[derive(Serialize)]
pub(crate) struct Approval {
    pub actor: String,
    pub approved_at_utc: String,
    pub audit_id: i64,
}

pub(crate) enum ApprovalResult {
    Missing,
    Stale,
    Approved(RunReview),
}

pub(crate) fn build_revision() -> Option<&'static str> {
    let revision = env!("GAZFLOW_BUILD_REVISION");
    (!revision.is_empty()).then_some(revision)
}

pub(super) fn requires_access(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT protected FROM v2_access_policy WHERE singleton=1",
        [],
        |row| row.get(0),
    )?)
}

impl ScenarioRepo {
    /// Persist the first protected startup, including for databases restored from a snapshot.
    pub(crate) fn configure_access(&self, protected: bool) -> Result<()> {
        let mut conn = self.conn.lock().expect("db lock");
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if protected {
            tx.execute(
                "UPDATE v2_access_policy SET protected=1 WHERE singleton=1 AND protected=0",
                [],
            )?;
        }
        ensure!(
            requires_access(&tx)? == protected,
            "base protégée, GAZFLOW_ACCESS_FILE requis"
        );
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn start_audit(
        &self,
        identity: Option<(&str, &str)>,
        method: &str,
        route: &str,
        denied: Option<StatusCode>,
    ) -> Result<i64> {
        let mut conn = self.conn.lock().expect("db lock");
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (actor, role) = identity.unzip();
        let status = denied.map(|status| status.as_u16());
        let id = tx.query_row(
            "INSERT INTO v2_access_audit
                (actor, role, method, route, http_status, finished_at_utc, server_version, build_revision)
             VALUES (?1, ?2, ?3, ?4, ?5,
                     CASE WHEN ?5 IS NOT NULL THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') END,
                     ?6, ?7) RETURNING id",
            params![actor, role, method, route, status, env!("CARGO_PKG_VERSION"), build_revision()],
            |row| row.get(0),
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub(crate) fn finish_audit(&self, id: i64, status: StatusCode) -> Result<()> {
        let conn = self.conn.lock().expect("db lock");
        let updated = conn.execute(
            "UPDATE v2_access_audit
             SET http_status = ?2, finished_at_utc = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1 AND http_status IS NULL",
            params![id, status.as_u16()],
        )?;
        ensure!(updated == 1, "action d'audit non ouverte");
        Ok(())
    }

    pub(crate) fn audit_page(&self, before: Option<i64>) -> Result<Vec<AuditEvent>> {
        let conn = self.conn.lock().expect("db lock");
        let mut query = conn.prepare(
            "SELECT id, started_at_utc, finished_at_utc, actor, role, method, route, http_status,
                    server_version, build_revision
             FROM v2_access_audit WHERE ?1 IS NULL OR id < ?1 ORDER BY id DESC LIMIT ?2",
        )?;
        let cursor = query.query_map(params![before, AUDIT_PAGE_SIZE + 1], |row| {
            Ok(AuditEvent {
                id: row.get(0)?,
                started_at_utc: row.get(1)?,
                finished_at_utc: row.get(2)?,
                actor: row.get(3)?,
                role: row.get(4)?,
                method: row.get(5)?,
                route: row.get(6)?,
                http_status: row.get(7)?,
                server_version: row.get(8)?,
                build_revision: row.get(9)?,
            })
        })?;
        Ok(cursor.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn schema_version(&self) -> Result<i64> {
        let conn = self.conn.lock().expect("db lock");
        Ok(
            conn.query_row("SELECT max(version) FROM v2_store_migrations", [], |row| {
                row.get(0)
            })?,
        )
    }

    /// Copy the result and all existing decisions for this ID from one SQLite snapshot.
    /// Normally there is at most one decision. Only the matching revision is returned.
    pub(crate) fn run_review(&self, id: &str) -> Result<Option<(V2RunRecord, RunReview)>> {
        let (snapshot, decisions) = {
            let mut conn = self.conn.lock().expect("db lock");
            let tx = conn.transaction()?;
            let Some(snapshot) = Snapshot::read(&tx, id)? else {
                return Ok(None);
            };
            let decisions = tx
                .prepare(
                    "SELECT actor, approved_at_utc, audit_id, revision_sha256
                 FROM v2_run_approvals WHERE run_id = ?1",
                )?
                .query_map([id], |row| Ok((row.get::<_, String>(3)?, approval(row)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            tx.commit()?;
            (snapshot, decisions)
        };
        let revision_sha256 = snapshot.revision();
        let approval = decisions
            .into_iter()
            .find_map(|(digest, decision)| (digest == revision_sha256).then_some(decision));
        let review = RunReview {
            run_id: id.to_owned(),
            revision_sha256,
            approval,
        };
        Ok(Some((snapshot.run, review)))
    }

    pub(crate) fn approve_run(
        &self,
        id: &str,
        expected: &str,
        actor: &str,
        audit_id: i64,
    ) -> Result<ApprovalResult> {
        let snapshot = {
            let conn = self.conn.lock().expect("db lock");
            Snapshot::read(&conn, id)?
        };
        let Some(snapshot) = snapshot else {
            return Ok(ApprovalResult::Missing);
        };
        self.approve_snapshot(&snapshot, expected, actor, audit_id)
    }

    fn approve_snapshot(
        &self,
        snapshot: &Snapshot,
        expected: &str,
        actor: &str,
        audit_id: i64,
    ) -> Result<ApprovalResult> {
        if snapshot.revision() != expected {
            return Ok(ApprovalResult::Stale);
        }
        let id = snapshot.run.id.as_str();
        let mut conn = self.conn.lock().expect("db lock");
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Another process may have changed the JSON or ZIP while hashing. Compare
        // bytes borrowed from SQLite under the write lock without copying or hashing again.
        match tx
            .query_row(CONTENT, [id], |row| snapshot.matches(row))
            .optional()?
        {
            None => return Ok(ApprovalResult::Missing),
            Some(false) => return Ok(ApprovalResult::Stale),
            Some(true) => {}
        }
        let mut review = RunReview {
            run_id: id.to_owned(),
            revision_sha256: expected.to_owned(),
            approval: tx
                .query_row(
                    "SELECT actor, approved_at_utc, audit_id FROM v2_run_approvals
                 WHERE run_id = ?1 AND revision_sha256 = ?2",
                    params![id, expected],
                    approval,
                )
                .optional()?,
        };
        if review.approval.is_none() {
            let approved_at_utc = tx.query_row(
                "INSERT INTO v2_run_approvals (run_id, revision_sha256, actor, audit_id)
                 VALUES (?1, ?2, ?3, ?4) RETURNING approved_at_utc",
                params![id, expected, actor, audit_id],
                |row| row.get(0),
            )?;
            review.approval = Some(Approval {
                actor: actor.to_owned(),
                approved_at_utc,
                audit_id,
            });
        }
        let updated = tx.execute(
            "UPDATE v2_access_audit
             SET http_status=200, finished_at_utc=strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id=?1 AND http_status IS NULL AND actor=?2
               AND role IN ('validator','admin')
               AND method='POST' AND route='/api/v2/runs/{run_id}/approval'",
            params![audit_id, actor],
        )?;
        ensure!(updated == 1, "audit d'approbation absent ou incohérent");
        tx.commit()?;
        Ok(ApprovalResult::Approved(review))
    }
}

const CONTENT: &str = "SELECT r.network_id, r.study_kind, r.result_json, z.archive_zip
    FROM v2_runs r LEFT JOIN v2_study_archives z ON z.run_id = r.id WHERE r.id = ?1";

struct Snapshot {
    run: V2RunRecord,
    zip: Option<Vec<u8>>,
}

impl Snapshot {
    fn read(conn: &Connection, id: &str) -> Result<Option<Self>> {
        Ok(conn
            .query_row(CONTENT, [id], |row| {
                Ok(Self {
                    run: V2RunRecord {
                        id: id.to_owned(),
                        network_id: row.get(0)?,
                        study_kind: row.get(1)?,
                        result_json: row.get(2)?,
                    },
                    zip: row.get(3)?,
                })
            })
            .optional()?)
    }

    fn matches(&self, row: &rusqlite::Row<'_>) -> rusqlite::Result<bool> {
        Ok(row.get_ref(0)?.as_str()? == self.run.network_id
            && row.get_ref(1)?.as_str()? == self.run.study_kind
            && row.get_ref(2)? == rusqlite::types::ValueRef::Text(self.run.result_json.as_bytes())
            && row.get_ref(3)?.as_blob_or_null()? == self.zip.as_deref())
    }

    fn revision(&self) -> String {
        let mut digest = Sha256::new();
        digest.update(b"gazflow-result-revision/v1\0");
        digest.update(Sha256::digest(&self.run.result_json));
        if let Some(zip) = &self.zip {
            digest.update(Sha256::digest(zip));
        }
        format!("{:x}", digest.finalize())
    }
}

fn approval(row: &rusqlite::Row<'_>) -> rusqlite::Result<Approval> {
    Ok(Approval {
        actor: row.get(0)?,
        approved_at_utc: row.get(1)?,
        audit_id: row.get(2)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_rechecks_the_exact_content_after_releasing_the_read_lock() {
        let repo = ScenarioRepo::open(None).unwrap();
        let run = V2RunRecord {
            id: "one".into(),
            network_id: "network".into(),
            study_kind: "transient".into(),
            result_json: r#"{"value":1}"#.into(),
        };
        repo.insert_v2_study(&run, &[0x42]).unwrap();
        let old = Snapshot::read(&repo.conn.lock().unwrap(), &run.id)
            .unwrap()
            .unwrap();
        let expected = old.revision();
        for change in [
            "UPDATE v2_runs SET result_json = '{\"value\":2}'",
            "UPDATE v2_runs SET result_json = '{\"value\":1}';
             UPDATE v2_study_archives SET archive_zip = X'43'",
            "DELETE FROM v2_study_archives",
        ] {
            repo.conn.lock().unwrap().execute_batch(change).unwrap();
            assert!(matches!(
                repo.approve_snapshot(&old, &expected, "validator", 1)
                    .unwrap(),
                ApprovalResult::Stale
            ));
        }
    }
}
