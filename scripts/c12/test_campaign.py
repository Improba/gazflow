"""Synthetic ledgers and process handles, no subprocesses launched."""
from copy import deepcopy
import unittest
from unittest.mock import Mock, patch

import campaign as c
from cases import OPENING, VARIANTS, audit, case, digest


def report(name):
    terminal, price, _ = VARIANTS[name]
    spec = case(name)
    result = {"limits": spec["limits"], "budget": spec["budget"], "frozen_until_s": 60}
    for guided, key in enumerate(("reference", "cost_guided")):
        rejected = guided and name == "strict"
        last = 30 * (3 + terminal) if guided else 123
        bought = 60 + (120 if guided else 90) + last
        total = 300 + (180 if guided else 150) + price * last + 18
        gap = .5 if guided else 0
        attempt = {"status": "rejected" if rejected else "verified", "solver_status": "converged",
                   "reason": "schedule gap" if rejected else None,
                   "plan": {"choices": [0, guided, guided]},
                   "evidence": {"accepted_steps": 19, "last_accepted_time_s": 180,
                       "frozen_prefix_steps": 6, "frozen_prefix_sha256": "a" * 64, "delivered_kg": {"d": 360},
                       "max_boundary_error_kg_s": 0, "max_outage_flow_kg_s": 0, "outage_observations": 7,
                       "unresolved_events": [], "absolute_balance_error_kg": 1e-10,
                       "pressure_margin_pa": {"value_si": 10}, "capacity_margin_kg_s": {"value_si": 0},
                       "ramp_margin_kg_s_per_s": {"value_si": .001},
                       "cost": {"purchased_kg": {"a": bought, "b": 90}, "total_eur": total,
                                "operating_cost_eur": 18, "electricity_eur": 0},
                       "fuel_kg": 0, "opening_stock_kg": OPENING,
                       "terminal_stock_kg": OPENING + bought - 270 - gap,
                       "scheduled_mass_balance_difference_kg": gap}}
        result[key] = {"attempts": [attempt], "selected": None if rejected else 0}
    result["comparison"] = None if name == "strict" else {
        "frozen_prefix_matches": True, "terminal_stock_difference_kg": 30 * terminal - 3.5,
        "savings_eur": (123 - 30 * (3 + terminal)) * price - 30}
    return result


def ledger():
    rows = []
    free = 1 << 30
    for label, slots in c.policies(4, free).items():
        ids = [0, 1, 3, 6]
        jobs = []
        masks = c.partitions(ids, slots)
        for index, name in enumerate(VARIANTS):
            slot = index % slots
            start = index // slots * 100 + index
            jobs.append({"slot": slot, "name": name, "input_sha256": digest(case(name)),
                         "start_ns": start, "end_ns": start + 80, "cpu_s": 1e-8, "rss_kib": 100,
                         "affinity": masks[slot], "cpus": len(masks[slot]), "result": report(name)})
        rows.append({"policy": label, "slots": slots, "rounds": 1, "round": 0, "binary": "d" * 64,
                     "free_bytes": free, "host_capacity": 22, "host": {"ids": ids, "quota": 4,
                     "memory_limit": 2 * free}, "jobs": jobs,
                     "elapsed_ns": 800, "sampled_cgroup_peak_bytes": 1000})
    return rows


class TestC12(unittest.TestCase):
    def test_budget_and_memory_admission(self):
        for size in (1, 2, 4):
            for slots in c.policies(size, 1 << 30).values():
                masks = c.partitions(list(range(size)), slots)
                self.assertEqual(len(masks) * len(masks[0]), size)
                self.assertEqual(sorted(sum(masks, [])), list(range(size)))
        self.assertEqual(c.policies(4, c.RESERVE + 2*c.PER_CASE)["auto"], 2)
        with self.assertRaises(ValueError):
            c.policies(4, c.RESERVE)
        with self.assertRaises(ValueError):
            c.partitions([0, 0, 2, 3], 2)

    def test_cost_service_and_prefix_verification(self):
        result = c.summarize(ledger())
        self.assertEqual(result["accounts"]["reference"]["savings_eur"], 78)
        self.assertIsNone(result["accounts"]["strict"]["savings_eur"])
        for key, bad in [("delivered_kg", {"d": 359}), ("terminal_stock_kg", OPENING - 1),
                         ("frozen_prefix_sha256", "9" * 64), ("unresolved_events", [1]),
                         ("absolute_balance_error_kg", .001), ("max_outage_flow_kg_s", .01)]:
            data = report("reference")
            data["cost_guided"]["attempts"][0]["evidence"][key] = bad
            with self.assertRaises(ValueError, msg=key):
                audit("reference", data)

    def test_no_incomplete_pass_overlap_wrong_hash_or_reordered_plan(self):
        rows = ledger()
        with self.assertRaises(ValueError):
            c.summarize(rows[:-1])
        for key, bad in [("input_sha256", "a" * 64), ("name", "other"), ("slot", 1),
                         ("start_ns", 60), ("affinity", [0]), ("cpus", 2)]:
            changed = deepcopy(rows)
            changed[0]["jobs"][1][key] = bad
            with self.assertRaises(ValueError, msg=key):
                c.summarize(changed)
        rows[1]["jobs"][1]["result"]["cost_guided"]["attempts"][0]["evidence"]["accepted_steps"] += 1
        with self.assertRaises(ValueError):
            c.summarize(rows)

    def test_interrupt_reaps_all_started_children(self):
        child, output = Mock(), Mock()
        child.poll.return_value = None
        with patch.object(c, "memory", return_value=0), patch.object(
            c, "launch", side_effect=[(child, output), KeyboardInterrupt()]
        ):
            with self.assertRaises(KeyboardInterrupt):
                c.execute("mock", {"ids": [0, 1], "memory_limit": 2**30}, 2)
        child.kill.assert_called_once()
        child.wait.assert_called_once()
        output.close.assert_called_once()


if __name__ == "__main__":
    unittest.main()
