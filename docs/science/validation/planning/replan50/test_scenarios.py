"""Contrôles sans archives GasLib ni binaire du moteur."""
from decimal import Decimal
import json
from math import fsum
from unittest import TestCase
from unittest.mock import patch

from controle50 import (CUT, DT, FINE, SAVE, SHA, Combined, Shifted, account, decision, readings)
from choix import COMBINED_SHA


def stream(last=0., damaged=False):
    yield json.dumps(dict(event="initial", trial="truth", protocol_sha256=SHA, offset_s=SAVE,
                          stamp={"solver_options": {"step_control": {"max_seconds": FINE}}},
                          schedule={"knots": [{"conditions": {"mass_injection_kg_s": {"sink_122": -10}}}]}))
    for t in range(SAVE+FINE, CUT+1, FINE):
        if damaged and t == SAVE+FINE:
            continue
        p, q, d = Combined().command("truth", t, 0)
        yield json.dumps(dict(event="sample", time_s=t,
                              p={"innode_416": p if t != CUT else last, "innode_382": q},
                              injections={"sink_122": -10-d}))
    yield json.dumps(dict(event="complete", steps=(CUT-SAVE)//FINE, rejected=0))


class Scenarios(TestCase):
    def test_arrival_cutoff_and_empty_interval(self):
        obs = readings(stream())
        self.assertEqual(obs, readings(stream(last=1e12)))
        self.assertEqual([r["received_s"] for r in obs], [81000, 86100])
        self.assertAlmostEqual(Combined().fit(obs)["max_residual_pa"], 32.)
        with self.assertRaisesRegex(ValueError, "grille"):
            readings(stream(damaged=True))
        obs[1]["received_s"] = CUT+1
        with self.assertRaisesRegex(ValueError, "horloge"):
            Combined().fit(obs)

    def test_shift_preserves_delivery_only_over_full_day(self):
        forecast = Combined()
        forecast.fit(readings(stream()))
        runs = []
        for model in (Combined(), Shifted()):
            end = model.fit(readings(stream()))["endpoint_pa"]
            extra = []
            for t in range(CUT+FINE, 2*CUT+1, FINE):
                a, b = [model.command("actual_"+p, t, end) for p in ("hold", "quarter")]
                self.assertEqual(a[1:], b[1:])
                extra.append(a[2])
                for name in ("hold", "quarter"):
                    self.assertEqual(model.command(name, t, end), forecast.command(name, t, end))
            self.assertAlmostEqual(FINE*fsum(extra), 20231.25)
            runs.append(extra)
        self.assertEqual(runs[0][:10800//FINE], runs[1][:10800//FINE])
        self.assertEqual(runs[0][21600//FINE-1]-runs[1][21600//FINE-1], 5.)
        self.assertEqual(runs[0][32400//FINE-1]-runs[1][32400//FINE-1], -5.)

    def test_mixed_grid_and_strict_mass_limit(self):
        steps = [DT]*(SAVE//DT) + [FINE]*((CUT-SAVE)//FINE)
        rows = [dict(dt=step, extra=0., supply_kg_s=1., served_kg_s=1., fuel_kg_s=0.,
                     pipe_flux=Decimal(0), external=Decimal(0), stock_kg=10., step_error_kg=0.,
                     cumulative_error_kg=0., power_w=0., shaft_w=0.) for step in steps]

        def defects(delta):
            rows[-1].update(cumulative_error_kg=delta, step_error_kg=delta)
            return account(rows, {"sink_122": [1.]*len(rows)}, 10., 0, Decimal(str(delta)),
                           {"sink_122": 1.}, False)

        at_limit = defects(1e-7)
        self.assertEqual(at_limit["delivery_kg"], CUT)
        self.assertFalse(at_limit["failures"])
        for error in (1.01e-7, -1.01e-7):
            self.assertCountEqual(defects(error)["failures"],
                                  ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg"))

    def test_three_prices_and_protocol_guard(self):
        fake = dict(protocol_sha256=COMBINED_SHA, forecast={
            "hold": dict(fuel_kg=200., premium_supply_kg=200.),
            "quarter": dict(fuel_kg=196., premium_supply_kg=300.)})
        with patch("choix50.choose", return_value=fake):
            ranks = decision(None)["rankings"]
            self.assertEqual([r["premium_eur_kg"] for r in ranks], [0, .02, .018616])
            self.assertEqual([r["nominal"] for r in ranks], ["quarter", None, "quarter"])
            fake["protocol_sha256"] = SHA
            with self.assertRaisesRegex(ValueError, "prévision"):
                decision(None)

    def test_native_samples_between_common_steps_are_hashed(self):
        from hashlib import sha256
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from suivi50 import common_steps

        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "actual").mkdir()
            path = folder / "actual/actual_hold.jsonl"
            lines = [json.dumps({"time_s": t, "event": "sample"})+"\n"
                     for t in range(CUT+FINE, 2*CUT+1, FINE)]
            digest = sha256("".join(lines).encode()).hexdigest()
            report = {"executions": {"actual_hold": {"dt_s": FINE, "steps": len(lines),
                                                      "samples_sha256": digest}}}
            for modified in (False, True):
                if modified:
                    lines[0] = lines[0].replace("}", ', "altered": true}')
                path.write_text(json.dumps({"trial": "actual_hold", "offset_s": CUT})+"\n"+
                                "".join(lines)+'{"event":"complete"}\n')
                rows = common_steps(folder, report, "actual_hold")
                if modified:
                    with self.assertRaisesRegex(ValueError, "journal"):
                        list(rows)
                else:
                    self.assertEqual([r["time_s"] for r in rows], list(range(CUT+DT, 2*CUT+1, DT)))

    def test_telemetry_only_excluded_outside_samples(self):
        from compare50 import stable_log_row

        self.assertEqual(stable_log_row(b'{"event":"complete","runtime_s":12,"steps":100}'),
                         stable_log_row(b'{"event":"complete","runtime_s":42,"steps":100}'))
        self.assertNotEqual(stable_log_row(b'{"event":"complete","runtime_s":12,"steps":101}'),
                            stable_log_row(b'{"event":"complete","runtime_s":12,"steps":100}'))
        self.assertNotEqual(stable_log_row(b'{"event":"sample","runtime_s":12}'),
                            stable_log_row(b'{"event":"sample","runtime_s":42}'))
