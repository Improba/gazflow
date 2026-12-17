"""Small adversarial rows, independent of the Rust export."""
from copy import deepcopy
from unittest import TestCase

from reference import OUTAGES
from verify import check_attempt, check_trial, costs, scenarios, unique


def active():
    return {
        "audit": {
            "machine": "a", "mode": "compression", "speed_per_s": 3.27,
            "fuel": 0.02, "gross": 6.56, "pipe": 6.54, "useful": 6.54,
            "entry_pa": 3e6, "head_pa": 3.5e6, "pressure_pa": 3300469.80050,
            "accepted": True, "violations": [],
        },
        "status": "verified", "reason": None, "eur_h": 62,
    }


class Adversarial(TestCase):
    def test_no_disappearing_fuel_or_invalid_replay(self):
        check_attempt(active(), 0.20, 6.54, False)
        for key, wrong in [("gross", 6.54), ("useful", 6.56), ("pressure_pa", 3300000),
                           ("fuel", 0), ("speed_per_s", 11), ("mode", "bypass"),
                           ("entry_pa", float("nan")), ("accepted", False)]:
            row = active()
            row["audit"][key] = wrong
            with self.assertRaises(ValueError):
                check_attempt(row, 0.20, 6.54, False)
        with self.assertRaises(ValueError):
            check_attempt(active(), 0.20, 6.54, True)

    def test_refusals_require_correct_physical_margin(self):
        row = active()
        row.update(status="not_found", reason="operating limits", eur_h=None)
        row["audit"].update(gross=6.57, useful=6.55, pipe=6.55, pressure_pa=3299840.63146,
                            accepted=False)
        with self.assertRaises(ValueError):
            check_attempt(row, 0.20, 6.55, False)
        row["audit"]["violations"] = [{
            "object": "load", "quantity": "node_pressure", "side": "min",
            "value_si": -159.36854, "tolerance_si": 0.01,
        }]
        check_attempt(row, 0.20, 6.55, False)
        row["audit"]["violations"][0]["tolerance_si"] = 100
        with self.assertRaises(ValueError):
            check_attempt(row, 0.20, 6.55, False)

    def test_hiding_a_configuration_or_repricing_is_rejected(self):
        trial = {"rate": 6.54, "attempts": [active()], "winner": "a",
                 "eur_h": 62, "problem_sha256": "1" * 64}
        check_trial(trial, 0.20, "b", 6.54, set())
        for loss in ("a", "nominal"):
            with self.assertRaises(ValueError):
                check_trial(trial, 0.20, loss, 6.54, set())
        for key, value in [("winner", "b"), ("eur_h", 12), ("rate", 6.5)]:
            wrong = deepcopy(trial)
            wrong[key] = value
            with self.assertRaises(ValueError):
                check_trial(wrong, 0.20, "b", 6.54, set())

    def test_outage_and_field_uniqueness(self):
        with self.assertRaises(ValueError):
            scenarios([{"outage": None}, {"outage": None}])
        with self.assertRaises(ValueError):
            scenarios([{"outage": None}, {"outage": {"kind": "pipe", "id": "pipe"}}])
        with self.assertRaises(ValueError):
            unique([("fuel", 0.02), ("fuel", 0.)])

    def test_equal_service_and_common_outages_constrain_the_cost_comparison(self):
        losses = [None, *({"kind": "machine", "station_id": "station", "id": unit}
                          for unit in ("a", "b")),
                  *({"kind": key, "id": key} for key in ("station", "pipe", "entry"))]
        maxima = {
            "base": dict(zip(OUTAGES, [7.96, 7.96, 6.54, None, None, None], strict=True)),
            "larger": dict(zip(OUTAGES, [7.98, 7.96, 7.98, None, None, None], strict=True)),
        }

        def horizon(year, geometry, machine, operating):
            demand = 6 if year == 0 else 7
            cases = []
            for loss, best in zip(losses, maxima[geometry].values(), strict=True):
                cases.append({
                    "outage": loss, "verified": best,
                    "reserve_upper": (8 if best else 0) - 1.1 * demand,
                    "reserve_margin": best - 1.1 * demand if best else None,
                    "unserved": [0, max(0, demand - best)] if best else [demand, demand],
                })
            return {"year": year, "demand": demand, "machine": machine,
                    "discounted_operation": operating / 1.1**year,
                    "worst": [demand, demand], "cases": cases}

        first = horizon(0, "base", "a", 6200)
        raw = {
            "unchanged": {"investment": 0, "present_cost": 13340.59521518,
                          "horizons": [first, horizon(5, "base", "b", 11500)]},
            "upgrade": {"investment": 4000 / 1.1**5, "present_cost": 12533.39749520,
                        "horizons": [first, horizon(5, "larger", "a", 6200)]},
        }
        costs(raw, maxima)
        for field, value in [("year", 4), ("demand", 6), ("worst", [0, 0]),
                             ("discounted_operation", 6200)]:
            altered = deepcopy(raw)
            altered["upgrade"]["horizons"][1][field] = value
            with self.assertRaises(ValueError):
                costs(altered, maxima)
        raw["upgrade"]["investment"] = 4000
        with self.assertRaises(ValueError):
            costs(raw, maxima)
