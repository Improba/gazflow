import json
import unittest
from read import FILES, REG, TARGET, decode, measure
from read import accept, valve_margins, verify_fields


class CounterExamples(unittest.TestCase):
    def test_loss_and_setpoint(self):
        # Even with a correct outlet, the two 1 bar terminal losses consume 2 bar.
        self.assertEqual(valve_margins(341825, 141825)["drop_lower"], 0)
        self.assertEqual(valve_margins(341824, 141825)["drop_lower"], -1)
        self.assertEqual(valve_margins(5000000, 1101326)["outlet"], -1)

    def test_refused_or_unsupplied(self):
        base = dict(balance=True, service=True, local=False, sink_margin_pa=-1, open=True)
        other = dict(balance=True, service=True, local=True, sink_margin_pa=1, active=True)
        self.assertTrue(accept(base, other))
        for failure in ("balance", "service", "local", "active"):
            self.assertFalse(accept(base, {**other, failure: False}))
        self.assertFalse(accept(base, {"refusal": "test"}))
        self.assertFalse(accept({**base, "sink_margin_pa": 0}, other))

    def test_keep_solver_refusals(self):
        parts = []
        for key in ("A", "B"):
            begin = dict(case=key, inputs=FILES, device=REG,
                         target_pa=TARGET if key == "B" else None,
                         network="a"*64, baseline="b"*64, gas="c"*64,
                         controls="b"*64 if key == "A" else "d"*64,
                         continuity=1e-12, relative=1e-8, max_cell_m=2000,
                         anchor_audit="r08-islands/v1")
            end = dict(case=key, refusal=dict(status="not_converged", reason="witness"))
            parts += ["R08-BEGIN " + json.dumps(begin), "R08-END " + json.dumps(end)]
        pair = decode("\n".join(parts).encode())
        refused, _ = measure(pair["B"], {}, {}, {})
        self.assertEqual(refused["refusal"]["reason"], "witness")
        for incomplete in (parts[:-1], parts+parts, parts[2:]):
            with self.assertRaises(ValueError):
                decode("\n".join(incomplete).encode())

    def test_missing_node_and_nonfinite(self):
        for bad in [{}, {"x": None}, {"x": float("nan")}, {"x": -5}]:
            with self.assertRaises(ValueError):
                verify_fields(bad, {"x"}, True)


if __name__ == "__main__":
    unittest.main()
