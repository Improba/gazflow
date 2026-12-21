"""Non-régression des critères R03 appliqués aux deux séries."""
import json
import unittest

from verifier import ALTERNATE, ORIGINAL, HERE, C, command, propagation


class Verification(unittest.TestCase):
    def test_only_mesh_changes(self):
        for close in (True, False):
            for (n, dt), (other, step) in zip(ORIGINAL, ALTERNATE, strict=True):
                a, b = command(n, dt, close), command(other, step, close)
                a["request"]["closure"]["max_cell_length_m"] = C["length_m"] / other
                self.assertEqual(a, b)

    def test_euler_restarts(self):
        before = [i/8 for i in range(1, 55)]
        times = before + [6.8125 + i/8 for i in range(7)] + [7.671875, 7.78125, 7.890625, 8]
        full = propagation(64, times, 6.75, 11)
        short = propagation(64, times, 6.75, 1)
        self.assertTrue(all(full[t] == short[t] for t in before))
        self.assertAlmostEqual(full[8]-2999500, -18.92254, places=4)
        self.assertAlmostEqual(short[8]-2999500, -5.38552, places=4)

    def test_results(self):
        groups = json.loads((HERE / "comparaison.json").read_text())["cases"]
        original = groups["original"]
        self.assertIn("caractéristiques pressure_pa", original["64-close"]["failures"])
        for n in (128, 256):
            for tag in ("open", "close"):
                self.assertIn("raffinement pressure_pa", original[f"{n}-{tag}"]["refinement_failures"])
        control = groups["control"]
        self.assertEqual(len(control), 6)
        for row in control.values():
            self.assertFalse(row["failures"])
            self.assertFalse(row.get("refinement_failures"))
        self.assertGreater(control["192-close"]["ratios"]["pressure_pa"], 0.599)
        other = groups["alternative"]
        self.assertEqual(len(other), 6)
        for tag in ("open", "close"):
            for (n, dt), action in zip(ALTERNATE, (6.75, 6.6875, 6.65625), strict=True):
                row = other[f"{n}-{tag}"]
                self.assertFalse(row["failures"])
                self.assertFalse(row.get("refinement_failures"))
                self.assertEqual(row["action_s"], action if tag == "close" else None)
                self.assertLess(row["pressure_margin_pa"], 0)
                for ratio in row.get("ratios", {}).values():
                    self.assertLessEqual(ratio, C["refinement_ratio"])
                self.assertEqual(row["accepted_steps"], 8/dt + (tag == "close"))


if __name__ == "__main__":
    unittest.main()
