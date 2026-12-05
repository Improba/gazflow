//! SQLite storage for published v2 study runs.

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS v2_runs (
    id           TEXT PRIMARY KEY NOT NULL,
    network_id   TEXT NOT NULL,
    study_kind   TEXT NOT NULL,
    result_json  TEXT NOT NULL
);
";

pub(crate) struct V2RunRecord {
    pub id: String,
    pub network_id: String,
    pub study_kind: String,
    pub result_json: String,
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

impl ScenarioRepo {
    /// Ouvre (ou crée) la base à `path`. Si `path` est `None`, utilise un DB en mémoire
    /// (utile pour les tests).
    pub fn open(path: Option<&Path>) -> Result<Self> {
        let conn = match path {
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
        conn.execute_batch(SCHEMA)
            .with_context(|| "initialisation du schéma SQLite")?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub(crate) fn insert_v2_run(&self, run: &V2RunRecord) -> Result<()> {
        let conn = self.conn.lock().expect("db lock");
        conn.execute(
            "INSERT INTO v2_runs (id, network_id, study_kind, result_json) VALUES (?1, ?2, ?3, ?4)",
            params![run.id, run.network_id, run.study_kind, run.result_json],
        )?;
        Ok(())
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
