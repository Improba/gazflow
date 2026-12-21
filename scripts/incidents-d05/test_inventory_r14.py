"""R14 experiment guards. The solver gets no regime, labels, or future frames."""
from copy import deepcopy
from hashlib import sha256
import unittest

from clock_r14 import HERE, INCIDENTS, verify_incidents, freeze
from inventory_r14 import check_mass, datasets, encode


class IndependentInventory(unittest.TestCase):
    def test_both_versions_of_the_diagnostic_are_checked(self):
        data = (HERE / INCIDENTS).read_bytes()
        original = freeze(HERE)[0]["sources_sha256"][INCIDENTS]
        with self.assertRaisesRegex(ValueError, "source différente"):
            verify_incidents(data + b" ", original)
        with self.assertRaisesRegex(ValueError, "source initiale différente"):
            verify_incidents(data, "0" * 64)

    def test_reserved_trajectories_and_separate_labels(self):
        clock, holdout = datasets()
        self.assertEqual(clock[0], "clock")
        _, cases, observations, labels, _ = holdout
        self.assertEqual(len(cases), 12)
        self.assertEqual(sum(case["samples"] for case in cases), 491)
        self.assertEqual(sha256(encode(observations)).hexdigest(),
                         "1296349feca6adcd2ea3e1528d6e9d3eb5027b95e9469839f80924051ebd3b3c")
        self.assertEqual(sha256(encode(labels)).hexdigest(),
                         "183fecdfca598a5f65a01db4d98ef3ce6ff1f65bb79430335014a73d7b9e4305")
        for run in observations["runs"]:
            self.assertEqual(set(run), {"frames", "id"})
            for frame in run["frames"]:
                self.assertEqual(set(frame), {"cycle", "pressure_a", "pressure_b", "sections", "utc_ms"})

    def test_audit_rejects_artificial_alarm_or_missing_section(self):
        _, _, observations, _, base = next(datasets())
        sample = observations["runs"][0]["frames"][0]
        run = {"frames": [sample]}
        reference = {"assessments": [{
            "utc_ms": 0, "missing_inputs": [], "pressure_observable": True,
            "pressure_disagreement_pa": 0, "alarms": [],
            "unobservable_sections": ["amont", "aval"], "balances": {},
        }]}
        check_mass(run, reference, reference, base["thresholds"])
        for field, altered in (
            ("alarms", [{"kind": "simulated_loss", "location": None}]),
            ("unobservable_sections", ["aval"]),
            ("pressure_observable", False),
        ):
            changed = deepcopy(reference)
            changed["assessments"][0][field] = altered
            with self.subTest(field=field), self.assertRaises(ValueError):
                check_mass(run, reference, changed, base["thresholds"])
