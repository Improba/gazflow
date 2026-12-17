import copy
import json
import math
import unittest

import regulator_switch as reader


def fixture():
    rows = []
    for cells, dt in reader.GRIDS:
        samples, mode = [], "flow"
        for i in range(1, round(3 / dt) + 1):
            t = i * dt
            expected = reader.reference(t)
            samples.append(dict(expected, t=t, changed=expected["mode"] != mode,
                                step_kg=0., cumulative_kg=0.))
            mode = expected["mode"]
        rows.append(dict(cells=cells, dt_s=dt, p0_pa=reader.P0, samples=samples))
    return rows


def transcript(rows):
    return "".join("R03-REG " + json.dumps(row) + "\n" for row in rows) + (
        "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n")


class TestSwitch(unittest.TestCase):
    def test_exact_pulse(self):
        x = reader.reference(2.)
        self.assertEqual(x["mode"], "pressure")
        self.assertEqual(x["p_pa"], 4500000.)
        self.assertAlmostEqual(x["out_kg_s"], 50 + 0.4 * math.pi)
        self.assertAlmostEqual(reader.reference(0.)["mass_kg"],
                               (reader.P0+500.) * 0.16 * math.pi / 100.)
        self.assertEqual(reader.reference(3.)["mode"], "flow")
        result = reader.audit(transcript(fixture()))
        self.assertEqual(result["common_intervals_s"], [[1.3125, 1.34375], [2.65625, 2.6875]])

    def test_reject_incomplete_or_failed_run(self):
        good = fixture()
        for bad in (good[:-1], good+[good[-1]], good[::-1]):
            with self.assertRaises(ValueError):
                reader.audit(transcript(bad))
        with self.assertRaises(ValueError):
            reader.audit(transcript(good).replace("result: ok", "result: FAILED"))

    def test_reject_drift_and_missing_change(self):
        for field, value in (("t", 2.), ("p_pa", math.nan), ("in_kg_s", 40.), ("out_kg_s", 50.),
                             ("step_kg", .001), ("mass_kg", 0.), ("cumulative_kg", .01),
                             ("changed", False), ("mode", "flow")):
            with self.subTest(field=field):
                rows = fixture()
                switch = next(s for s in rows[0]["samples"] if s["changed"])
                switch[field] = value
                with self.assertRaises(ValueError):
                    reader.audit(transcript(rows))

    def test_reject_shift_even_when_switch_count_is_preserved(self):
        rows = fixture()
        samples = rows[-1]["samples"]
        i = next(i for i, row in enumerate(samples) if row["changed"])
        samples[i].update(mode="flow", changed=False)
        samples[i+1]["changed"] = True
        with self.assertRaises(ValueError):
            reader.audit(transcript(rows))

    def test_reject_failed_refinement_below_point_limit(self):
        rows = copy.deepcopy(fixture())
        common = next(s for s in rows[-1]["samples"] if s["t"] == 0.5)
        common["out_kg_s"] += .001
        with self.assertRaisesRegex(ValueError, "refinement"):
            reader.audit(transcript(rows))
