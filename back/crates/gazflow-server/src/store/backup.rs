//! Verified and non-overwriting SQLite snapshot and restore operations.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, backup::Backup};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;

const SNAPSHOT: &str = "studies.sqlite";
const MANIFEST: &str = "manifest.json";
const FORMAT: &str = "gazflow-sqlite-snapshot/v1";

/// Evidence recorded at the snapshot point for independent restore verification.
#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct BackupManifest {
    format: String,
    snapshot_utc: String,
    sha256: String,
    byte_count: u64,
    evidence: DatabaseEvidence,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
struct DatabaseEvidence {
    schema_version: i64,
    protected: bool,
    archived_runs: i64,
    study_archives: i64,
    network_revisions: i64,
    jobs: i64,
    audit_events: i64,
    last_audit_id: i64,
    approvals: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    connector_grants: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    connector_attestations: Option<i64>,
}

/// Copies a transactionally consistent database to a new snapshot directory.
pub fn backup_database(source: &Path, snapshot_dir: &Path) -> Result<BackupManifest> {
    let mut source = readonly(source).context("ouverture de la base source")?;
    fs::create_dir(snapshot_dir).context("création d'un nouveau répertoire de sauvegarde")?;
    let snapshot = NamedTempFile::new_in(snapshot_dir)?;
    let source_snapshot = source.transaction()?;
    // Reading a database page pins the same snapshot used by the backup API.
    let snapshot_utc = source_snapshot.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now') FROM sqlite_schema LIMIT 1",
        [],
        |row| row.get(0),
    )?;
    {
        let mut destination = Connection::open(snapshot.path())?;
        {
            let backup = Backup::new(&source_snapshot, &mut destination)?;
            backup.run_to_completion(128, Duration::from_millis(25), None)?;
        }
        source_snapshot.commit()?;
        let journal_mode: String =
            destination.query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))?;
        ensure!(journal_mode == "delete", "la copie doit être autonome");
    }
    let copy = readonly(snapshot.path())?;
    let evidence = inspect(&copy)?;
    drop(copy);
    let (sha256, byte_count) = digest(snapshot.path())?;
    let manifest = BackupManifest {
        format: FORMAT.to_owned(),
        snapshot_utc,
        sha256,
        byte_count,
        evidence,
    };

    snapshot.as_file().sync_all()?;
    snapshot.persist_noclobber(snapshot_dir.join(SNAPSHOT))?;
    let mut output = NamedTempFile::new_in(snapshot_dir)?;
    serde_json::to_writer_pretty(&mut output, &manifest)?;
    output.write_all(b"\n")?;
    output.as_file().sync_all()?;
    output.persist_noclobber(snapshot_dir.join(MANIFEST))?;
    sync_directory(snapshot_dir)?;
    sync_directory(parent(snapshot_dir))?;
    Ok(manifest)
}

/// Restores a validated snapshot to a new database file without overwriting existing state.
pub fn restore_database(snapshot_dir: &Path, target: &Path) -> Result<BackupManifest> {
    let mut bytes = Vec::new();
    File::open(snapshot_dir.join(MANIFEST))
        .context("lecture du manifeste")?
        .take(65537)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 65536, "manifeste trop volumineux");
    let manifest: BackupManifest = serde_json::from_slice(&bytes)?;
    ensure!(manifest.format == FORMAT, "format de sauvegarde inconnu");
    ensure_vacant(target)?;

    let mut staged = NamedTempFile::new_in(parent(target))?;
    let snapshot_path = snapshot_dir.join(SNAPSHOT);
    let snapshot_file = File::open(snapshot_path).context("ouverture de la base sauvegardée")?;
    let bytes = io::copy(
        &mut snapshot_file.take(manifest.byte_count.saturating_add(1)),
        staged.as_file_mut(),
    )?;
    ensure!(
        bytes == manifest.byte_count,
        "taille SQLite différente du manifeste"
    );
    let (sha256, _) = digest(staged.path())?;
    ensure!(
        sha256 == manifest.sha256,
        "empreinte SQLite différente du manifeste"
    );

    let verify = readonly(staged.path())?;
    ensure!(
        inspect(&verify)? == manifest.evidence,
        "inventaire restauré différent du manifeste"
    );
    drop(verify);
    staged.as_file().sync_all()?;
    ensure_vacant(target)?;
    staged.persist_noclobber(target)?;
    sync_directory(parent(target))?;
    Ok(manifest)
}

// Do not follow dangling links. SQLite may create or recover from a sidecar when opened.
fn ensure_vacant(target: &Path) -> Result<()> {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let mut entry = target.as_os_str().to_os_string();
        entry.push(suffix);
        match fs::symlink_metadata(&entry) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
            Ok(_) => anyhow::bail!("cible ou fichier annexe SQLite déjà présent"),
        }
    }
    Ok(())
}

fn readonly(path: &Path) -> Result<Connection> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(connection)
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn sync_directory(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn inspect(conn: &Connection) -> Result<DatabaseEvidence> {
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    ensure!(integrity == "ok", "contrôle d'intégrité SQLite en échec");
    let violations = scalar(conn, "SELECT count(*) FROM pragma_foreign_key_check")?;
    ensure!(violations == 0, "références SQLite incohérentes");
    let schema_version = super::migration_version(conn)?.context("version de la base manquante")?;
    let protected = schema_version >= 4 && super::access::requires_access(conn)?;
    let archived_runs = scalar(conn, "SELECT count(*) FROM v2_runs")?;
    let study_archives = scalar(conn, "SELECT count(*) FROM v2_study_archives")?;
    let network_revisions = if schema_version >= 2 {
        scalar(conn, "SELECT count(*) FROM v2_network_revisions")?
    } else {
        0
    };
    let jobs = if schema_version >= 3 {
        scalar(conn, "SELECT count(*) FROM v2_jobs")?
    } else {
        0
    };
    let (audit_events, last_audit_id, approvals) = if schema_version >= 4 {
        (
            scalar(conn, "SELECT count(*) FROM v2_access_audit")?,
            scalar(conn, "SELECT coalesce(max(id), 0) FROM v2_access_audit")?,
            scalar(conn, "SELECT count(*) FROM v2_run_approvals")?,
        )
    } else {
        (0, 0, 0)
    };
    let (connector_grants, connector_attestations) = if schema_version >= 5 {
        (
            Some(scalar(conn, "SELECT count(*) FROM v2_connector_grants")?),
            Some(scalar(conn, "SELECT count(*) FROM v2_connector_attestations")?),
        )
    } else {
        (None, None)
    };
    Ok(DatabaseEvidence {
        schema_version,
        protected,
        archived_runs,
        study_archives,
        network_revisions,
        jobs,
        audit_events,
        last_audit_id,
        approvals,
        connector_grants,
        connector_attestations,
    })
}

fn scalar(conn: &Connection, sql: &str) -> rusqlite::Result<i64> {
    conn.query_row(sql, [], |row| row.get(0))
}

fn digest(path: &Path) -> io::Result<(String, u64)> {
    let mut hashing = Sha256::new();
    let mut input = File::open(path)?;
    let mut buffer = [0; 64 * 1024];
    let mut length = 0;
    loop {
        let count = input.read(&mut buffer)?;
        if count == 0 {
            return Ok((format!("{:x}", hashing.finalize()), length));
        }
        hashing.update(&buffer[..count]);
        length += count as u64;
    }
}
