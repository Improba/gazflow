"""Access separation and seals only. Does not read any trajectory file or launch scoring."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import holdout as h


def trajectory():
    return {"samples":[dict(time_s=i*1440, pressure_pa_abs=[8.0e6]*122,
                            mass_flow_kg_s=[350.]*122) for i in range(2,61)]}


def encode(obj):
    return json.dumps(obj).encode()


class HoldoutTests(unittest.TestCase):
    def test_mask_and_origin(self):
        row = trajectory()
        manifest, visible = h.prepare(encode(row))
        packets = list(map(json.loads, visible.splitlines()))
        self.assertEqual(len(packets), 59)
        self.assertEqual(packets[0]["time_s"],1440)
        self.assertEqual(json.loads(manifest)["origin_s"],2880)
        for sample in row["samples"]:
            for key in h.e.TARGETS:
                sample[h.P if key[0]=="p" else h.Q][int(key[1:])] = 1.
        modified, unchanged = h.prepare(encode(row))
        self.assertEqual(visible, unchanged)
        self.assertNotEqual(manifest, modified)
        self.assertNotEqual(visible, h.a.encode(h.a.observations(row["samples"])))
        self.assertEqual(set(packets[24]["readings"]), {"q0","q81","q121"})
        self.assertEqual(set(packets[49]["readings"]), {"p0","p40","p81","p121"})
        self.assertGreater(packets[29]["readings"]["p40"]-packets[28]["readings"]["p40"],74000)

    def test_bad_series(self):
        for bad in ({"time_s":1}, {h.P:[1.]*121}, {h.Q:[-10.]*122}):
            row = trajectory()
            row["samples"][3].update(bad)
            with self.assertRaises(ValueError):
                h.prepare(encode(row))

    def test_blind_commit_detects_change(self):
        with TemporaryDirectory() as path:
            folder = Path(path)
            manifest, visible = h.prepare(encode(trajectory()))
            (folder/h.MANIFEST).write_bytes(manifest)
            (folder/h.OBS).write_bytes(visible)
            predicted = [dict(time_s=(i+1)*1440,uncertain=True,targets=None,
                              diagnostics=dict(balance_kg=0.)) for i in range(59)]
            (folder/h.PRED).write_bytes(h.a.encode(predicted))
            seal = h.committed(folder)[0]
            predicted[2]["diagnostics"]["balance_kg"] = 1e-10
            (folder/h.PRED).write_bytes(h.a.encode(predicted))
            self.assertNotEqual(seal,h.committed(folder)[0])
            (folder/h.OBS).write_bytes(b"")
            with self.assertRaises(ValueError):
                h.committed(folder)
