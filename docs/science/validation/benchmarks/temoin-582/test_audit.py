"""Oracles synthétiques du lecteur. Aucune donnée hydraulique requise."""
import unittest

import audit
import xml_limits


def fixture(dt=300, dx=2000):
    keys = audit.SENSORS + [f"n{i}" for i in range(578)]
    ids = audit.STATIONS + [f"pipe_{i}" for i in range(278)] + [f"s{i}" for i in range(326)]
    rows = []
    for t in range(0, 43201, dt):
        x = audit.level(t)
        p = [5e6] * 582
        p[0] += 500 * x
        for j, ratio in enumerate(audit.commanded_ratios(x)):
            p[2*j + 5] = 5e6 * ratio
        rows.append(dict(
            time_s=t, pressure_pa=p, flow_kg_s=[1.] * 609,
            sinks_kg_s=[2 + a * x for a in (0.6, 0.5, -0.3, 0.4, 0.35, 0.25)],
            linepack_kg=10_000 + 5 * x, boundary_kg=5 * x, balance_kg=0, cell_kg_s=0,
            stations=[dict(id=k, compression=True, inlet_kg_s=1., shaft_power_w=1000, violations=0)
                      for k in audit.STATIONS]))
    return dict(protocol="temoin-582-v1", mode="active", inputs=audit.INPUTS, threads=2,
                dt_s=dt, dx_m=dx, accepted=len(rows)-1, rejected=0, stages=2*(len(rows)-1),
                restarts=0, init_ms=2, simulate_ms=1000, nodes=[[k, 0, 6e6] for k in keys],
                links=[[k, keys[2*(i % 5)+4], keys[2*(i % 5)+5]] for i, k in enumerate(ids)],
                samples=rows, cells=896 if dx == 2000 else 1500, schedule="a", network="b")


class AuditTests(unittest.TestCase):
    def test_linear_ramp_and_energy(self):
        self.assertAlmostEqual(audit.level(10800), 0.25)
        self.assertEqual(audit.level(43200), 0)
        run = fixture()
        self.assertEqual(audit.energy_kwh(run["samples"], 0), 12)
        self.assertEqual(audit.assess(run)["total_kwh"], 60)

    def test_smoothed_controls_keep_the_300_second_knots(self):
        self.assertEqual(audit.station_level("smooth", 21600), 1)
        self.assertAlmostEqual(audit.station_level("balanced", 150),
                               audit.station_level("smooth", 300) / 2)
        self.assertEqual(audit.station_level("split", 7200), 1)
        run = fixture()
        run["mode"] = "smooth"
        self.assertFalse(audit.assess(run)["checks"]["station_operation"])
        for row in run["samples"]:
            x = audit.station_level("smooth", row["time_s"])
            for i, ratio in enumerate(audit.commanded_ratios(x)):
                row["pressure_pa"][2*i + 5] = 5e6 * ratio
        self.assertTrue(audit.assess(run)["checks"]["station_operation"])

    def test_time_and_completeness(self):
        runs = [fixture()] + [fixture(150), fixture(75), fixture(150, 1000)]
        result = audit.audit(runs)
        self.assertIsNone(result["time_ok"])
        self.assertFalse(result["active_witness_ok"])
        runs += [fixture(), fixture()]
        self.assertTrue(audit.audit(runs)["active_witness_ok"])
        runs[-1]["simulate_ms"] = runs[-2]["simulate_ms"] = 5000
        self.assertFalse(audit.audit(runs)["time_ok"])

    def test_balance_and_operating_limits_are_independent(self):
        run = fixture()
        run["samples"][2]["boundary_kg"] += 0.01
        run["samples"][1]["stations"][0]["compression"] = False
        run["nodes"][0][2] = 4e6
        report = audit.assess(run)
        self.assertEqual(report["nodes_outside_bounds"], 1)
        self.assertFalse(report["checks"]["mass"])
        self.assertFalse(report["checks"]["station_operation"])

    def test_xml_checks_all_signs_and_ports(self):
        run = fixture()
        nodes = {k: ("innode", dict(pressureMin=lo, pressureMax=hi)) for k, lo, hi in run["nodes"]}
        links = {k: (a, b, dict(flowMin=0, flowMax=3)) for k, a, b in run["links"]}
        nodes["sink_9"][1].update(flowMin=0, flowMax=3)
        nodes["sink_9"] = ("sink", nodes["sink_9"][1])
        for row in run["samples"]:
            row["injections_kg_s"] = [-1.] + 581 * [0.]
        ports = xml_limits.check_ports(run, (nodes, links), audit.TOL)
        self.assertTrue(ports["terminal_limits_ok"] and ports["branch_limits_ok"])
        run["samples"][2]["injections_kg_s"][0] = 2.
        run["samples"][4]["flow_kg_s"][-1] = -3.
        links["pipe_0"][2].update(pressureMax=3e6)
        ports = xml_limits.check_ports(run, (nodes, links), audit.TOL)
        self.assertEqual(ports["max_terminal_flow_gaps_kg_s"], {"sink_9": 2})
        self.assertEqual(ports["max_branch_flow_gaps_kg_s"], {"s325": 3})
        self.assertGreater(ports["max_branch_pressure_gaps_pa"]["pipe_0"], 0)

    def test_missing_data_or_different_study(self):
        for key in ("nodes", "links", "samples"):
            run = fixture()
            run[key].pop()
            with self.assertRaises((ValueError, KeyError)):
                audit.audit([run])
        a, b = fixture(), fixture()
        b["schedule"] = "different"
        with self.assertRaises(ValueError):
            audit.audit([a, b])
        a["samples"][10]["flow_kg_s"][3] = float("nan")
        with self.assertRaises(ValueError):
            audit.audit([a])

    def test_transient_difference_before_last_step(self):
        a, b = fixture(), fixture(150)
        b["samples"][10]["pressure_pa"][223] += 1001
        self.assertFalse(audit.compare(a, b)["within_limits"])
        b["samples"][10]["pressure_pa"][223] -= 1001
        b["samples"][9]["stations"][3]["shaft_power_w"] *= 3
        self.assertFalse(audit.compare(a, b)["within_limits"])


if __name__ == "__main__":
    unittest.main()
