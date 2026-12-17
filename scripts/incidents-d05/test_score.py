"""R14 reference scoring: one true detection, one miss, one false alarm and one gap."""
import unittest

from score import campaign, score_run, summarize

KIND = "simulated_loss"
LOCATION = {"resolved": "amont", "candidates": ["amont"]}


def note(start, end):
    return {"kind": KIND, "place": "amont", "start_utc_ms": start, "end_utc_ms": end}


class ReferenceScoring(unittest.TestCase):
    def test_campaign_requires_the_complete_protocol_grid_even_on_normal_runs(self):
        protocol = {"thresholds": {"cadence_ms": 10},
                    "scenarios": {"holdout": [{"id": "test", "samples": 3}]}}
        truth = {"schema_version": "gazflow-incidents-truth/v1", "runs": [
            {"id": "test", "regime": "stable", "normal_only": True, "events": []}]}

        def assess(times):
            frames = [{"utc_ms": t, "pressure_observable": True, "balances": {},
                       "unobservable_sections": [], "alarms": []} for t in times]
            return campaign(protocol, truth, {
                "schema_version": "gazflow-incidents-diagnoses/v1",
                "runs": [{"id": "test", "assessments": frames}]})

        self.assertEqual(assess([0, 10, 20])["total"][KIND]["frames"], 3)
        for times in ([0], [10, 20, 30], [0, 10, 20, 30], [0, 10, 10], [0, 10, 20.0]):
            with self.subTest(times=times), self.assertRaises(ValueError):
                assess(times)

    def test_r14(self):
        truth = {"regime": "pointe", "normal_only": False,
                 "events": [note(10, 30), note(60, 70)]}
        frames = []
        for time in range(0, 100, 10):
            observed = time not in (60, 70)
            frames.append({
                "utc_ms": time, "pressure_observable": observed,
                "balances": {"amont": {}} if observed else {},
                "unobservable_sections": [] if observed else ["amont"],
                "alarms": [{"kind": KIND, "location": LOCATION}]
                if time in (20, 30, 80) else [],
            })
        run = score_run(truth, {"id": "r14", "assessments": frames}, 10)
        scores = summarize([run], KIND)
        self.assertEqual((scores["precision"], scores["recall"]), (0.5, 0.5))
        self.assertEqual((scores["missed_events"], scores["false_alarm_events"]), (1, 1))
        self.assertEqual(scores["delays_ms"], {"min": 10, "median": 10, "max": 10})
        self.assertEqual(scores["missed_fully_unobservable"], 1)
        self.assertEqual(run["unobservable"]["amont"],
                         [{"start_utc_ms": 60, "through_utc_ms": 70, "samples": 2}])

    def test_continuous_alarm_cannot_match_twice(self):
        truth = {"regime": "stable", "normal_only": False, "events": [note(10, 20), note(40, 50)]}
        frames = [{"utc_ms": time, "pressure_observable": True,
                   "balances": {"amont": {}}, "unobservable_sections": [],
                   "alarms": [{"kind": KIND, "location": LOCATION}]}
                  for time in range(10, 60, 10)]
        run = score_run(truth, {"id": "r14", "assessments": frames}, 10)
        self.assertEqual(len(run["kinds"][KIND]["detected"]), 1)
        self.assertEqual(len(run["kinds"][KIND]["missed"]), 1)


if __name__ == "__main__":
    unittest.main()
