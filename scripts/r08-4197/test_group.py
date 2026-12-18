"""Small independent tests. Enable the archived negative witnesses with DAT and AB_LOG."""
import copy
import json
from pathlib import Path
import sys
import unittest

from group import ADDED, TARGETS, accept, branch, decode_c, evaluate
from read import REG, corpus, decode

DAT = AB_LOG = None


def fake_log(begin, data, end):
    rows = ["R08-BEGIN " + json.dumps(begin)]
    rows += ["R08-DATA " + json.dumps(dict(case="C", field=k, data=list(v.items())))
             for k, v in data.items()]
    rows += ["R08-END " + json.dumps(end), "test result: ok. 1 passed; 0 failed;"]
    return "\n".join(rows).encode()


class Decisions(unittest.TestCase):
    def test_partial_or_displaced_violation(self):
        summary = dict(balance=True, service=True)
        branches = {k:dict(active=True, delivered=True, local=True) for k in TARGETS}
        self.assertTrue(accept(summary, branches, set(), False))
        self.assertFalse(accept(summary, branches, {"sink_1"}, False))
        self.assertFalse(accept(summary, branches, set(), True))
        self.assertFalse(accept({"refusal": {}}, {}, set(), False))
        for key in summary:
            self.assertFalse(accept({**summary, key: False}, branches, set(), False))
        for reg, obs in branches.items():
            for field in obs:
                changed = {**branches, reg: {**obs, field: False}}
                self.assertFalse(accept(summary, changed, set(), False))
        del branches[REG]
        self.assertFalse(accept(summary, branches, set(), False))

    def test_changed_command(self):
        b = dict(case="B", baseline="a"*64, controls="b"*64)
        c = dict(case="C", baseline="a"*64, previous_controls=b["controls"],
                 controls="c"*64, added_targets_pa=ADDED)
        end = dict(case="C", refusal={"reason":"synthetic"})
        raw = fake_log(c, {}, end)
        self.assertEqual(decode_c(raw, b)[2], end)
        for bad in (raw+raw, raw[:-40], raw.replace(b"476325", b"476324"),
                    raw.replace(b"c"*64, b"b"*64)):
            with self.assertRaises(ValueError):
                decode_c(bad, b)


class Original(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not DAT:
            raise unittest.SkipTest("provide DAT and archived A/B log")
        cls.source = corpus(DAT)
        cls.raw = AB_LOG.read_bytes()
        cls.screen = evaluate(DAT, cls.raw)
        b, cls.data, e = decode(cls.raw)["B"]
        cls.c = dict(b, case="C", previous_controls=b["controls"],
                     controls="c"*64, added_targets_pa=ADDED)
        cls.end = dict(e, case="C")

    def test_topology(self):
        census = self.screen["counts"]
        self.assertEqual((census["no_bypass"], census["bridge"], census["single_exit"]),
                         (103,25,8))
        g = self.screen["groups"]
        self.assertEqual(g["controlValve_64"]["screen"], "outlet_boundary")
        self.assertEqual(g["controlValve_59"]["screen"], "no_withdrawal")
        self.assertEqual(g["controlValve_28"]["screen"], "direct_port")
        self.assertEqual(g["controlValve_119"]["screen"], "other_device")
        rates = "signed_rates_thousand_normal_m3_h"
        self.assertLess(g["controlValve_17"][rates]["pipe_656"], 0)
        self.assertLess(g["controlValve_120"][rates]["pipe_3449"], 0)
        self.assertEqual(g[REG][rates]["pipe_1166"], 0)

    def test_relabelled_B(self):
        c = evaluate(DAT, self.raw, fake_log(self.c, self.data, self.end))
        self.assertFalse(c["group_effect"])
        self.assertTrue(c["branches"][REG]["active"])
        self.assertFalse(any(c["branches"][k]["active"] for k in ADDED))

    def test_refusal(self):
        err = dict(case="C", refusal={"status":"not_converged","reason":"synthetic"})
        c = evaluate(DAT, self.raw, fake_log(self.c, {}, err))
        self.assertFalse(c["group_effect"])
        self.assertEqual(c["C"]["refusal"], err["refusal"])

    def test_port_is_not_sink(self):
        d = copy.deepcopy(self.data)
        k = "controlValve_62"
        g = self.screen["groups"][k]
        d["modes"][k] = d["modes"][REG]
        for n in g["nodes"]:
            d["p"][n] = ADDED[k]
        local = lambda: branch(k, g, d, self.source)
        self.assertTrue(local()["active"] and local()["local"])
        d["p"][g["sink"]] = g["range_pa"][1]+1
        self.assertTrue(local()["active"])
        self.assertFalse(local()["local"])
        d["p"][g["sink"]] = ADDED[k]
        d["flow"][k] = 1e5
        self.assertFalse(local()["local"])
        d["injection"][g["sink"]] = 0
        self.assertFalse(local()["delivered"])


if __name__ == "__main__":
    if len(sys.argv) == 3:
        DAT, AB_LOG = map(Path, sys.argv[1:])
        del sys.argv[1:]
    unittest.main()
