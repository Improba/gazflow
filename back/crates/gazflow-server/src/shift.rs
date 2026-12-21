//! Durable replay of an offline synthetic shift. This store is independent of
//! the HTTP database. Each action commits one immutable event and its new head.
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use gazflow_core::result::Fingerprint;
use gazflow_study::{
    anticipation::CycleReport,
    measurement_replay::Archive,
    surveillance::{Collector, Surveillance},
};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

const LEGACY: i32 = 0x47465331; // GFS1
const APPLICATION: i32 = 0x47465332; // GFS2
const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_ACTIONS: usize = 6_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema: String,
    first_utc_ms: i64,
    archive: Archive,
    actions: Vec<Action>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    kind: Kind,
    utc_ms: i64,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Tick,
    Receive,
    Publish,
}

struct Shift {
    producer: Surveillance,
    collector: Collector,
}

fn hash<T: Serialize>(value: &T) -> Result<String> {
    Ok(Fingerprint::from_bytes(&serde_json::to_vec(value)?)
        .as_str()
        .to_owned())
}

impl Shift {
    // When recovering, a stored hydraulic report is mandatory for each tick.
    // Rebuild every receipt with the original first delivery time.
    fn apply(&mut self, action: &Action, stored: Option<&[u8]>) -> Result<String> {
        let now = action.utc_ms;
        if matches!(action.kind, Kind::Tick) {
            if let Some(bytes) = stored {
                let report: CycleReport = serde_json::from_slice(bytes)?;
                ensure!(
                    report.processed_at_utc_ms == now,
                    "heure du rapport incompatible"
                );
                self.producer.restore_cycle(report)?;
            } else {
                self.producer.tick(now)?;
            }
            hash(&self.producer.records().last().context("cycle absent")?)
        } else {
            ensure!(stored.is_none_or(|b| b.is_empty()), "rapport inattendu");
            let index = self.producer.acknowledged();
            let sent = match action.kind {
                Kind::Receive => self.producer.receive(&mut self.collector, now)?,
                Kind::Publish => self.producer.publish(&mut self.collector, now)?,
                Kind::Tick => unreachable!(),
            };
            ensure!(sent, "aucun message en attente");
            hash(&(
                self.producer.acknowledged(),
                &self.collector.receipts()[index],
            ))
        }
    }
}

// Bind the journal format to the head from the very first action. Never
// retry a failed integrity check by dropping fields from newer receipts.
fn initial_head(application: i32, identity: &str) -> Result<String> {
    match application {
        LEGACY => Ok(identity.to_owned()),
        APPLICATION => hash(&(APPLICATION, identity)),
        _ => anyhow::bail!("format de journal de surveillance inconnu"),
    }
}

fn open(path: &Path, identity: &str) -> Result<Connection> {
    // Never initialize an existing unrecognized file or a service database.
    ensure!(
        path.file_name().is_some() && path != Path::new(":memory:"),
        "chemin du journal invalide"
    );
    let mut create = fs::OpenOptions::new();
    create.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        create.mode(0o600);
    }
    let fresh = match create.open(path) {
        Ok(_) => true,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            ensure!(
                path.symlink_metadata()?.file_type().is_file(),
                "journal non ordinaire"
            );
            false
        }
        Err(e) => return Err(e.into()),
    };
    let mut db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA synchronous = FULL;")?;
    if fresh {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.pragma_update(None, "application_id", APPLICATION)?;
        tx.execute_batch("CREATE TABLE shift(id INTEGER PRIMARY KEY CHECK(id=1), input TEXT NOT NULL, n INTEGER NOT NULL, head TEXT NOT NULL) STRICT;
                          CREATE TABLE events(seq INTEGER PRIMARY KEY, report BLOB NOT NULL) STRICT;")?;
        tx.execute(
            "INSERT INTO shift VALUES(1,?1,0,?2)",
            params![identity, initial_head(APPLICATION, identity)?],
        )?;
        tx.commit()?;
    }
    Ok(db)
}

fn recover(
    db: &mut Connection,
    producer: Surveillance,
    input: &str,
    actions: &[Action],
) -> Result<(Shift, usize, String)> {
    let tx = db.transaction()?;
    let app: i32 = tx.pragma_query_value(None, "application_id", |r| r.get(0))?;
    let mut chain = initial_head(app, input)?;
    let (source, n, head): (String, usize, String) =
        tx.query_row("SELECT input,n,head FROM shift WHERE id=1", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    ensure!(
        source == input && n <= actions.len(),
        "archive ou chronologie différente"
    );
    let mut shift = Shift {
        producer: if app == LEGACY {
            producer.into_legacy()?
        } else {
            producer
        },
        collector: Collector::default(),
    };
    {
        let mut stmt = tx.prepare("SELECT seq, report FROM events ORDER BY seq")?;
        let mut rows = stmt.query([])?;
        for (i, action) in actions[..n].iter().enumerate() {
            let row = rows.next()?.context("journal tronqué")?;
            ensure!(row.get::<_, usize>(0)? == i, "ordre des actions altéré");
            let bytes: Vec<u8> = row.get(1)?;
            let digest = shift.apply(action, Some(&bytes))?;
            chain = hash(&(chain, i, digest))?;
        }
        ensure!(
            rows.next()?.is_none() && chain == head,
            "journal incohérent avec sa version ou ses actions"
        );
    }
    tx.commit()?;
    if app == LEGACY {
        eprintln!(
            "Journal GFS1 repris sans diagnostic secondaire des débits. Utiliser un journal neuf pour ce diagnostic."
        );
    }
    Ok((shift, n, head))
}

pub(super) fn run(input: &Path, journal: &Path, until: Option<usize>) -> Result<()> {
    let mut bytes = vec![];
    fs::File::open(input)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_BYTES,
        "étude de surveillance supérieure à 16 Mio"
    );
    let request: Request = serde_json::from_slice(&bytes)?;
    let actions = &request.actions;
    let end = until.unwrap_or(actions.len());
    ensure!(
        request.schema == "gazflow-shift/v1"
            && !actions.is_empty()
            && actions.len() <= MAX_ACTIONS
            && end <= actions.len()
            && actions.windows(2).all(|p| p[0].utc_ms <= p[1].utc_ms),
        "version, nombre ou chronologie des actions invalide"
    );
    let identity = Fingerprint::from_bytes(&bytes);
    let producer = Surveillance::new(request.archive, request.first_utc_ms)?;
    let mut db = open(journal, identity.as_str())?;
    let (mut shift, restored, mut head) = recover(&mut db, producer, identity.as_str(), actions)?;
    ensure!(restored <= end, "le journal dépasse la coupure demandée");
    for (i, action) in actions.iter().enumerate().take(end).skip(restored) {
        let digest = shift
            .apply(action, None)
            .with_context(|| format!("action {}", i + 1))?;
        let report = match action.kind {
            Kind::Tick => serde_json::to_vec(
                &shift
                    .producer
                    .records()
                    .last()
                    .context("cycle absent")?
                    .cycle,
            )?,
            _ => Vec::new(),
        };
        let next = hash(&(&head, i, digest))?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(
            tx.execute(
                "UPDATE shift SET n=n+1, head=?1 WHERE id=1 AND n=?2 AND head=?3 AND input=?4",
                params![next, i, head, identity.as_str()]
            )? == 1,
            "journal modifié en parallèle"
        );
        tx.execute(
            "INSERT INTO events(seq,report) VALUES(?1,?2)",
            params![i, report],
        )?;
        tx.commit()?;
        head = next;
    }
    let committed = shift.producer.records().len();
    let pending = committed - shift.producer.acknowledged();
    let result = serde_json::json!({
        "schema":"gazflow-shift-result/v1", "input_sha256":identity,
        "head_sha256":head, "restored_actions":restored, "committed_actions":end,
        "schedule_complete":end==actions.len(), "cycles":committed,
        "pending_acknowledgements":pending, "receipts":shift.collector.receipts(),
    });
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, &result)?;
    writeln!(stdout)?;
    Ok(())
}
