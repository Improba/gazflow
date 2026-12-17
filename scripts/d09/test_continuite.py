"""Contre-exemples du rapport de continuité, sans serveur."""

import copy
import hashlib
from pathlib import Path
import sqlite3
import tempfile
import unittest

from preuve import checkpoint, compare, inventory, inventory_loss, summarize


def trace():
    return (
        {"status": "completed", "input_sha256": "f"*64, "block_count": 1,
         "result": {"run_id": "job", "status": "converged", "last_accepted_time_s": 2,
                    "accepted_step_count": 2}},
        [{"number": 1, "block": {"times_s": [1, 2], "outputs": [{"time_s": 2}],
                                 "checkpoint_sha256": "a"*64}}],
    )


class ProofTest(unittest.TestCase):
    def test_refuses_partial_or_duplicated_progress(self):
        for times in ([1], [1, 1], [2, 1], [1, 3], [0, 2]):
            with self.subTest(times=times), self.assertRaises(ValueError):
                job, blocks = trace()
                blocks[0]["block"]["times_s"] = times
                summarize(job, blocks, 2, [2])
        for outputs in ([], [{"time_s": 2}]*2, [{"time_s": 1}]):
            with self.subTest(outputs=outputs), self.assertRaises(ValueError):
                job, blocks = trace()
                blocks[0]["block"]["outputs"] = outputs
                summarize(job, blocks, 2, [2])

    def test_refuses_trajectory_or_input_drift(self):
        baseline = summarize(*trace(), 2, [2])
        for key in ("input_sha256", "blocks_sha256", "result_sha256"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                compare(baseline, dict(baseline, **{key: "9"*64}))

    def test_rejects_modified_snapshot_even_at_equal_counts(self):
        snapshot = {"jobs": {"a": "x"}, "blocks": {"a/1": "x"}, "audit": {"1": "x"}}
        live = copy.deepcopy(snapshot)
        live["jobs"]["lost"] = "y"
        live["audit"]["2"] = "y"
        self.assertEqual(inventory_loss(snapshot, snapshot, live)["jobs"], ["lost"])
        for table in snapshot:
            changed = copy.deepcopy(snapshot)
            changed[table] = dict.fromkeys(snapshot[table], "changed")
            with self.subTest(table=table), self.assertRaises(ValueError):
                inventory_loss(snapshot, changed, live)

    def test_refuses_changed_prefix_suffix_or_mapping(self):
        def digest(data):
            return hashlib.sha256(data).hexdigest()

        source = b"{}\n{}\n"
        cursor = {"next_sequence": 2, "byte_offset": 3,
                  "source_sha256": digest(source), "prefix_sha256": digest(source[:3])}
        checkpoint(source, cursor, 1, digest(b"x"), b"x")
        for data, mapping in [(source[:-1], b"x"), (b"[]\n{}\n", b"x"), (source, b"y")]:
            with self.assertRaises(ValueError):
                checkpoint(data, cursor, 1, digest(b"x"), mapping)
        with self.assertRaises(ValueError):
            checkpoint(source, dict(cursor, next_sequence=3), 1, digest(b"x"), b"x")

    def test_inventory_measures_each_record_and_preserves_a_missing_database(self):
        with tempfile.TemporaryDirectory() as name:
            path = Path(name) / "private.sqlite"
            with self.assertRaises(sqlite3.OperationalError):
                inventory(path)
            self.assertFalse(path.exists())
            db = sqlite3.connect(path)
            self.addCleanup(db.close)
            db.executescript("""
                CREATE TABLE v2_jobs (id TEXT PRIMARY KEY, digest TEXT);
                CREATE TABLE v2_job_blocks (job_id TEXT, number INTEGER, data TEXT);
                CREATE TABLE v2_access_audit (id INTEGER PRIMARY KEY, actor TEXT);
                INSERT INTO v2_jobs VALUES ('cold', 'version-1');
                INSERT INTO v2_job_blocks VALUES ('cold', 1, 'sample');
                INSERT INTO v2_access_audit VALUES (1, 'reader');
            """)
            before = inventory(path)
            db.executescript("""
                INSERT INTO v2_jobs VALUES ('late', 'version-1');
                INSERT INTO v2_job_blocks VALUES ('cold', 2, 'new');
                INSERT INTO v2_access_audit VALUES (2, 'editor');
            """)
            after = inventory(path)
            self.assertEqual(inventory_loss(before, before, after),
                             {"jobs": ["late"], "blocks": ["cold/2"], "audit": ["2"]})
            db.executescript("UPDATE v2_access_audit SET actor='forged' WHERE id=1;")
            with self.assertRaises(ValueError):
                inventory_loss(before, before, inventory(path))

    def test_fails_on_missing_blocks_or_negative_verdict(self):
        for changed in ({"status": "failed"}, {"block_count": 2},
                        {"result": {"status": "not_converged"}}):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                job, blocks = trace()
                summarize(job | changed, blocks, 2, [2])
        for number in [0, 2]:
            with self.subTest(number=number), self.assertRaises(ValueError):
                job, blocks = trace()
                blocks[0]["number"] = number
                summarize(job, blocks, 2, [2])
