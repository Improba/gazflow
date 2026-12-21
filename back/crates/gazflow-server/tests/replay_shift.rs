//! Restart both ends of a synthetic replay in separate operating-system processes.
#[allow(dead_code)]
#[path = "../../gazflow-study/examples/surveillance40/scenario.rs"]
mod scenario;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use rusqlite::Connection;
use scenario::at;
use serde_json::{Value, json};

fn submit(root: &Path, until: Option<usize>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gazflow-back"));
    command
        .env_remove("GAZFLOW_ACCESS_FILE")
        .arg("replay-shift")
        .arg(root.join("input.json"))
        .arg(root.join("shift.db"));
    if let Some(n) = until {
        command.arg(n.to_string());
    }
    command.output().unwrap()
}

fn result(root: &Path, until: Option<usize>) -> Value {
    let output = submit(root, until);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn prepare(root: &Path) {
    let mut actions = vec![];
    for m in 0..30 {
        actions.push(json!({"kind":"tick","utc_ms":at(m)+5000}));
        if m == 11 {
            actions.push(json!({"kind":"receive","utc_ms":at(m)+7000}));
            actions.push(json!({"kind":"receive","utc_ms":at(m)+9000}));
        }
        actions.push(json!({"kind":"publish","utc_ms":at(m)+12000}));
    }
    let input = json!({"schema":"gazflow-shift/v1","first_utc_ms":at(0),"archive":scenario::checked_archive(),"actions":actions});
    fs::write(root.join("input.json"), serde_json::to_vec(&input).unwrap()).unwrap();
}

#[test]
fn restart_before_ack_preserves_first_receipt_and_does_not_resolve_old_cycles() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    prepare(root);
    let prefix = result(root, Some(24));
    assert_eq!(prefix["pending_acknowledgements"], 1);
    assert_eq!(prefix["receipts"][11]["received_utc_ms"], at(11) + 7000);
    let db = Connection::open(root.join("shift.db")).unwrap();
    // Closing a connection rolls back an interrupted append, including its head.
    db.execute_batch(
        "BEGIN IMMEDIATE; INSERT INTO events VALUES(24,x'00'); UPDATE shift SET n=25;",
    )
    .unwrap();
    drop(db);
    let complete = result(root, None);
    assert_eq!(complete["restored_actions"], 24);
    assert_eq!(complete["pending_acknowledgements"], 0);
    let receipts = complete["receipts"].as_array().unwrap();
    assert_eq!(receipts.len(), 30);
    assert_eq!(&receipts[..12], prefix["receipts"].as_array().unwrap());
    assert_eq!(receipts[11]["verdict"], "alarm");
    assert_eq!(result(root, None)["head_sha256"], complete["head_sha256"]);
    assert!(!submit(root, Some(1)).status.success());
}

#[test]
fn wrong_input_damaged_record_and_truncation_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    prepare(root);
    result(root, Some(4));
    let path = root.join("input.json");
    let mut input: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    input["archive"]["source"] = "other".into();
    fs::write(path, serde_json::to_vec(&input).unwrap()).unwrap();
    assert!(!submit(root, None).status.success());
    prepare(root);
    let db = Connection::open(root.join("shift.db")).unwrap();
    let report: Vec<u8> = db
        .query_row("SELECT report FROM events WHERE seq=0", [], |row| {
            row.get(0)
        })
        .unwrap();
    let mut value: Value = serde_json::from_slice(&report).unwrap();
    value["elapsed_ms"] = json!(1024.5);
    db.execute(
        "UPDATE events SET report=?1 WHERE seq=0",
        [serde_json::to_vec(&value).unwrap()],
    )
    .unwrap();
    assert!(!submit(root, None).status.success());
    db.execute("UPDATE events SET report=?1 WHERE seq=0", [report])
        .unwrap();
    db.execute("DELETE FROM events WHERE seq=3", []).unwrap();
    assert!(!submit(root, None).status.success());
    assert_eq!(
        db.query_row("SELECT n FROM shift", [], |r| r.get::<_, usize>(0))
            .unwrap(),
        4
    );
}

#[test]
fn never_adopt_an_existing_unrelated_database() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    prepare(root);
    let path = root.join("shift.db");
    Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE TABLE unrelated(a INTEGER);")
        .unwrap();
    let before = fs::read(&path).unwrap();
    assert!(!submit(root, None).status.success());
    assert_eq!(before, fs::read(path).unwrap());
}

#[test]
fn older_journal_retains_original_receipts_and_newer_one_cannot_be_downgraded() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut archive = scenario::counter_archive();
    let mut index = archive
        .sensors
        .iter()
        .find(|s| s.id == "stock_up")
        .unwrap()
        .clone();
    index.id = "total_middle".into();
    index.location = index.id.clone();
    archive.sensors.push(index);
    let mut actions = vec![];
    for m in 0..4 {
        actions.push(json!({"kind":"tick","utc_ms":at(m)+5000}));
        actions.push(json!({"kind":"publish","utc_ms":at(m)+7000}));
    }
    let input = json!({"schema":"gazflow-shift/v1","first_utc_ms":at(0),"archive":archive,"actions":actions});
    fs::write(root.join("input.json"), serde_json::to_vec(&input).unwrap()).unwrap();
    let current = result(root, None);
    assert!(current["receipts"][2]["meter_discrepancies"]["down"].is_object());
    assert_eq!(current["receipts"], result(root, None)["receipts"]);
    let path = root.join("shift.db");
    let db = Connection::open(&path).unwrap();
    db.pragma_update(None, "application_id", 0x47465331)
        .unwrap();
    assert!(!submit(root, None).status.success());
    // Start from the exact initial state of the earlier SQLite writer.
    db.execute_batch("DELETE FROM events; UPDATE shift SET n=0, head=input;")
        .unwrap();
    drop(db);
    let prefix = result(root, Some(6));
    let legacy = result(root, None);
    assert_eq!(legacy["restored_actions"], 6);
    assert_eq!(legacy["receipts"][2], prefix["receipts"][2]);
    for m in 0..4 {
        let r = &legacy["receipts"][m];
        assert!(r.get("meter_discrepancies").is_none());
        for field in ["assessment", "verdict", "register_checks"] {
            assert_eq!(r[field], current["receipts"][m][field]);
        }
    }
    assert_eq!(legacy["head_sha256"], result(root, None)["head_sha256"]);
}
