//! Persistent transient campaigns. Only the current owner can append or finish.
//! Every reclaimed task must reproduce its existing blocks before appending.
use super::ScenarioRepo;
use anyhow::{Result, ensure};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};

pub(super) const MIGRATION: &str = "
CREATE TABLE v2_jobs (
 id TEXT PRIMARY KEY NOT NULL,
 network_id TEXT NOT NULL,
 digest TEXT NOT NULL,
 input TEXT NOT NULL,
 status TEXT NOT NULL CHECK (status IN ('queued','running','cancelled','failed','completed')),
 queued_at INTEGER NOT NULL DEFAULT (unixepoch()),
 started_at INTEGER,
 finished_at INTEGER,
 attempts INTEGER NOT NULL DEFAULT 0,
 owner TEXT,
 lease_until INTEGER,
 result TEXT,
 blocks INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX v2_pending ON v2_jobs(status,lease_until,queued_at);
CREATE TABLE v2_job_blocks (
 job_id TEXT NOT NULL REFERENCES v2_jobs(id) ON DELETE CASCADE,
 number INTEGER NOT NULL CHECK (number > 0),
 data TEXT NOT NULL,
 PRIMARY KEY (job_id,number)
) WITHOUT ROWID;
";

pub(crate) struct Claim {
    pub id: String,
    pub input: String,
    pub digest: String,
    pub owner: String,
    pub blocks: i64,
}

impl ScenarioRepo {
    /// An existing id denotes the same study only when its frozen inputs match.
    pub(crate) fn submit(
        &self,
        id: &str,
        network_id: &str,
        digest: &str,
        input: &str,
    ) -> Result<bool> {
        let mut db = self.conn.lock().unwrap();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO v2_jobs(id,network_id,digest,input,status)
                    VALUES (?1,?2,?3,?4,'queued') ON CONFLICT(id) DO NOTHING",
            params![id, network_id, digest, input],
        )?;
        let same = tx.query_row(
            "SELECT network_id=?2 AND digest=?3 AND input=?4 FROM v2_jobs WHERE id=?1",
            params![id, network_id, digest, input],
            |r| r.get(0),
        )?;
        tx.commit()?;
        Ok(same)
    }
    pub(crate) fn claim(&self, owner: &str) -> Result<Option<Claim>> {
        let db = self.conn.lock().unwrap();
        Ok(db
            .query_row(
                "UPDATE v2_jobs SET owner=?1,lease_until=unixepoch()+60,status='running',
              started_at=coalesce(started_at,unixepoch()),attempts=attempts+1
              WHERE id=(SELECT id FROM v2_jobs WHERE status='queued'
                OR (status='running' AND lease_until<=unixepoch()) ORDER BY queued_at,rowid LIMIT 1)
              RETURNING id,input,digest,blocks",
                [owner],
                |r| {
                    Ok(Claim {
                        id: r.get(0)?,
                        input: r.get(1)?,
                        digest: r.get(2)?,
                        blocks: r.get(3)?,
                        owner: owner.to_owned(),
                    })
                },
            )
            .optional()?)
    }

    pub(crate) fn owns(&self, claim: &Claim) -> Result<bool> {
        Ok(self.conn.lock().unwrap().query_row(
            "SELECT EXISTS(SELECT 1 FROM v2_jobs WHERE id=?1 AND owner=?2 AND status='running')",
            params![claim.id, claim.owner],
            |r| r.get(0),
        )?)
    }

    pub(crate) fn heartbeat(&self, id: &str, owner: &str) -> Result<bool> {
        Ok(self.conn.lock().unwrap().execute(
            "UPDATE v2_jobs SET lease_until=unixepoch()+60 WHERE id=?1 AND owner=?2 AND status='running'",
            params![id,owner])?==1)
    }

    pub(crate) fn check_block(&self, claim: &Claim, number: i64, data: &Value) -> Result<bool> {
        let data = serde_json::to_string(data)?;
        let mut db = self.conn.lock().unwrap();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Some(count) = tx
            .query_row(
                "SELECT blocks FROM v2_jobs WHERE id=?1 AND owner=?2 AND status='running'",
                params![claim.id, claim.owner],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
        else {
            return Ok(false);
        };
        ensure!(
            number > 0 && number <= count + 1,
            "numéro de bloc non consécutif"
        );
        if number <= count {
            let same: bool = tx.query_row(
                "SELECT data=?3 FROM v2_job_blocks WHERE job_id=?1 AND number=?2",
                params![claim.id, number, data],
                |r| r.get(0),
            )?;
            ensure!(same, "reprise refusée, écart dans le bloc {number}");
        } else {
            tx.execute(
                "INSERT INTO v2_job_blocks(job_id,number,data) VALUES (?1,?2,?3)",
                params![claim.id, number, data],
            )?;
            tx.execute(
                "UPDATE v2_jobs SET blocks=?2 WHERE id=?1",
                params![claim.id, number],
            )?;
        }
        tx.commit()?;
        Ok(true)
    }

    pub(crate) fn finish(&self, claim: &Claim, count: i64, result: &Value) -> Result<bool> {
        let mut db = self.conn.lock().unwrap();
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let rows=tx.execute("UPDATE v2_jobs SET status='completed',result=?3,finished_at=unixepoch(),owner=NULL,lease_until=NULL
           WHERE id=?1 AND owner=?2 AND status='running' AND blocks=?4",
           params![claim.id,claim.owner,serde_json::to_string(result)?,count])?;
        if rows == 0 {
            let still_owned: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM v2_jobs WHERE id=?1 AND owner=?2)",
                params![claim.id, claim.owner],
                |r| r.get(0),
            )?;
            ensure!(!still_owned, "reprise refusée, préfixe incomplet");
        }
        tx.commit()?;
        Ok(rows == 1)
    }

    pub(crate) fn fail_job(&self, claim: &Claim, error: &str) -> Result<()> {
        self.conn.lock().unwrap().execute("UPDATE v2_jobs SET status='failed',finished_at=unixepoch(),result=?3,owner=NULL,lease_until=NULL
             WHERE id=?1 AND owner=?2 AND status='running'",params![claim.id,claim.owner,json!({"reason":error}).to_string()])?;
        Ok(())
    }

    pub(crate) fn job(&self, id: &str) -> Result<Option<Value>> {
        let db = self.conn.lock().unwrap();
        let record=db.query_row("SELECT json_object(
            'id', id,'network_id',network_id,'input_sha256',digest,'status',status,'attempts',attempts,'block_count',blocks,
            'queued_at',queued_at,'started_at',started_at,'finished_at',finished_at,'result',json(result))
            FROM v2_jobs WHERE id=?1",[id],|r|r.get::<_,String>(0)).optional()?;
        record
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(Into::into)
    }

    pub(crate) fn cancel(&self, id: &str) -> Result<Option<Value>> {
        self.conn.lock().unwrap().execute("UPDATE v2_jobs SET status='cancelled',finished_at=unixepoch(),owner=NULL,lease_until=NULL
             WHERE id=?1 AND status IN ('queued','running')",[id])?;
        self.job(id)
    }

    pub(crate) fn blocks(&self, id: &str, after: i64, limit: usize) -> Result<Option<Value>> {
        ensure!(
            (1..=16).contains(&limit) && after >= 0,
            "page de blocs invalide"
        );
        let db = self.conn.lock().unwrap();
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM v2_jobs WHERE id=?1)",
            [id],
            |r| r.get(0),
        )?;
        if !exists {
            return Ok(None);
        }
        let mut stmt=db.prepare("SELECT number,data FROM v2_job_blocks WHERE job_id=?1 AND number>?2 ORDER BY number LIMIT ?3")?;
        let mut rows = stmt.query(params![id, after, limit + 1])?;
        let mut blocks = Vec::new();
        let mut next_after = None;
        while let Some(row) = rows.next()? {
            if blocks.len() == limit {
                next_after = Some(after + limit as i64);
                break;
            }
            let data: Value = serde_json::from_str(&row.get::<_, String>(1)?)?;
            let number: i64 = row.get(0)?;
            ensure!(number == after + blocks.len() as i64 + 1, "bloc manquant");
            blocks.push(json!({"number":number,"block":data}));
        }
        Ok(Some(
            json!({"id":id,"blocks":blocks,"next_after":next_after}),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn started(repo: &ScenarioRepo, id: &str) -> Claim {
        assert!(repo.submit(id, "gas", "hash", "input").unwrap());
        assert!(repo.submit(id, "gas", "hash", "input").unwrap());
        assert!(!repo.submit(id, "gas", "different", "other").unwrap());
        repo.claim("first").unwrap().unwrap()
    }
    #[test]
    fn expired_lease_reconstructs_prefix_once_and_fences_old_worker() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let db = ScenarioRepo::open(Some(file.path())).unwrap();
        let first = started(&db, "day");
        assert!(db.claim("other").unwrap().is_none());
        let block = json!({"times":[10,20],"outputs":[{"value":100}],"sha256":"a"});
        assert!(db.check_block(&first, 1, &block).unwrap());
        assert!(db.check_block(&first, 1, &block).unwrap());
        assert!(db.check_block(&first, 3, &block).is_err());
        assert!(db.heartbeat(&first.id, &first.owner).unwrap());
        db.conn
            .lock()
            .unwrap()
            .execute("UPDATE v2_jobs SET lease_until=0", [])
            .unwrap();
        let cold = ScenarioRepo::open(Some(file.path())).unwrap();
        let second = cold.claim("second").unwrap().unwrap();
        assert_eq!(second.blocks, 1);
        assert!(!db.heartbeat(&first.id, &first.owner).unwrap());
        assert!(!db.check_block(&first, 2, &block).unwrap());
        assert!(!db.finish(&first, 1, &json!({})).unwrap());
        assert!(
            cold.check_block(&second, 1, &json!({"different":true}))
                .is_err()
        );
        assert!(cold.check_block(&second, 1, &block).unwrap());
        assert!(cold.finish(&second, 0, &json!({})).is_err());
        assert!(cold.check_block(&second, 2, &block).unwrap());
        assert!(
            cold.finish(&second, 2, &json!({"status":"converged"}))
                .unwrap()
        );
        assert!(db.claim("third").unwrap().is_none());
        let status = db.cancel("day").unwrap().unwrap();
        assert_eq!(status["status"], "completed");
        assert_eq!(status["attempts"], 2);
        assert_eq!(status["result"]["status"], "converged");
        let page = db.blocks("day", 0, 1).unwrap().unwrap();
        assert_eq!(page["next_after"], 1);
        assert_eq!(page["blocks"][0]["block"], block);
        let last = db.blocks("day", 1, 1).unwrap().unwrap();
        assert!(last["next_after"].is_null());
        assert_eq!(last["blocks"][0]["number"], 2);
    }
    #[test]
    fn cancelled_jobs_are_terminal_and_nonexistent_ids_stay_absent() {
        let db = ScenarioRepo::open(None).unwrap();
        let first = started(&db, "a");
        assert!(db.cancel("z").unwrap().is_none());
        assert!(db.blocks("z", 0, 1).unwrap().is_none());
        assert!(db.submit("b", "gas", "hash", "input").unwrap());
        for id in ["a", "b"] {
            let once = db.cancel(id).unwrap().unwrap();
            assert_eq!(once["status"], "cancelled");
            assert_eq!(db.cancel(id).unwrap().unwrap(), once);
        }
        assert!(!db.check_block(&first, 1, &json!({})).unwrap());
        assert!(!db.finish(&first, 0, &json!({})).unwrap());
        assert!(db.claim("next").unwrap().is_none());
    }
}
