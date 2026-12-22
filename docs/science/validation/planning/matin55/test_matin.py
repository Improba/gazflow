import json
from pathlib import Path
import tempfile
import unittest

from controler import (BASE, HOURS, LEVELS, PEAK, START, admissible, clock, command, judge, pick,
                       rank, resumed)

RESULT = json.loads((Path(__file__).resolve().parent / "resultats.json").read_text())


def run(supply=100., premium=10., closing=1e6, failures=()):
    return dict(supply_kg=supply, change_kg=0., premium_supply_kg=premium, closing_kg=closing,
                failures=[*failures])


class Morning(unittest.TestCase):
    def test_commands(self):
        for plan in HOURS:
            self.assertEqual(command(plan, "annoncee")(None, START, None)[0::2], (PEAK, -3.75))
            self.assertEqual(command(plan, "annoncee")(None, START + 64800, None)[0::2], (BASE, 0.))
            self.assertEqual(len(HOURS[plan]), len(LEVELS[plan]))
        self.assertEqual(command("retour", "annoncee")(None, START + 5400, None)[0], (PEAK + BASE)/2)
        self.assertEqual(command("decaler", "annoncee")(None, START + 21600, None)[0], PEAK)
        self.assertEqual(command("garder", "realisee")(None, START + 10800, None)[2], 5.5)

    def test_clock_reaches_every_hour_and_midnight(self):
        for demand in ("annoncee", "realisee"):
            times = clock(demand)
            self.assertEqual(times, sorted(set(times)))
            self.assertTrue(set(range(3600, 64801, 3600)) <= set(times))
            self.assertEqual(times[-1], 64800)

    def test_no_winner_under_the_floor(self):
        self.assertIsNone(pick(dict(a=1., b=1. + 1e-5), 1e-4))
        self.assertEqual(pick(dict(a=1., b=1.1), 1e-4), "a")

    def test_refused_or_drained_plan_is_not_ranked(self):
        runs = dict(a=run(), b=run(supply=1., failures=["bilan"]), c=run(supply=1., closing=1e6 - 1.))
        self.assertEqual([*admissible(runs)], ["a"])
        self.assertEqual(runs["c"]["failures"], ["stock final différent"])

    def test_wrong_choice_is_reported(self):
        before = dict(rankings=rank(dict(garder=run(100.), decaler=run(90.))))
        after = dict(rankings=rank(dict(garder=run(90.), decaler=run(100.))))
        for row in judge(before, after):
            self.assertEqual(row["choice"]["nominal"], "decaler")
            self.assertAlmostEqual(row["regret_eur"]["nominal"], 5.)
            self.assertFalse(row["confirmed"]["nominal"])

    def test_resume_comparison_is_exact(self):
        with tempfile.TemporaryDirectory() as folder:
            a, b = Path(folder, "a"), Path(folder, "b")
            a.write_text('{"event":"sample","x":1}\n{"event":"sample","x":2}\n')
            b.write_text('{"event":"initial"}\n{"event":"sample","x":2}\n')
            self.assertTrue(resumed(a, b)["identical"])
            b.write_text('{"event":"sample","x":2.0}\n')
            self.assertFalse(resumed(a, b)["identical"])

    def test_published_result(self):
        self.assertEqual(RESULT["resume"], dict(steps=437, identical=True))
        for part in ("forecast", "actual"):
            for r in RESULT[part]["runs"].values():
                self.assertEqual(r["failures"], [])
                self.assertLessEqual(abs(r["independent_defect_kg"]), 1e-7)
            self.assertEqual(rank(RESULT[part]["runs"]), RESULT[part]["rankings"])
        self.assertEqual(judge(RESULT["forecast"], RESULT["actual"]), RESULT["verdict"])


if __name__ == "__main__":
    unittest.main()
