import unittest

from service40 import SINK_COUNT, TIMES, bind_exports, verify_service


def those_steps(times):
    sinks = [f"sink_{i}" for i in range(SINK_COUNT)]
    network = {"nodes": [{"id": sink, "kind": "exit"} for sink in sinks]
                        + [{"id": "source", "kind": "entry"}, {"id": "relay", "kind": "interior"}],
               "edges": [{"id": sink, "from": sink if i == 1 else "source", "to": "source" if i == 1 else sink, "kind": "pipe"}
                         for i, sink in enumerate(sinks)]
                        + [{"id": "cs", "from": "source", "to": "relay", "kind": "compressor_station", "fuel_gas_node": sinks[2]}]}
    series = {"interpolation": "linear", "points": [{"time_s": hour * 3600, "value": -2 - hour} for hour in range(25)]}
    study = {"network_sha256": "a" * 64, "conditions": {"pressure_pa_abs": {"source": 6e6}},
             "boundary_profiles": {"mass_injection_kg_s": {sink: series for sink in sinks}}}
    steps = []
    for time in times:
        rate = 2 + time / 3600
        # A reversed reach, asymmetric pipe end values and a remote fuel tap at a client.
        inlet = {sink: -rate if i == 1 else rate + .1 for i, sink in enumerate(sinks)}
        outlet = {sink: rate + 1 if i == 2 else -rate - .1 if i == 1 else rate for i, sink in enumerate(sinks)}
        steps.append({"time_s": time, "inlet_mass_flow_kg_s": inlet, "outlet_mass_flow_kg_s": outlet,
                      "compressor_stations": {"cs": {"fuel_kg_s": 1, "fuel_node_id": sinks[2]}}})
    last = times[-1] if times else None
    status = "converged" if times else "ill_posed"
    browser = {"run": "original", "network_sha256": study["network_sha256"], "status": status, "steps": len(times), "time_s": last}
    export = {"schema_version": "gazflow-export/v2", "kind": "transient",
              "result": {"run_id": browser["run"], "model_stamp": {"network_sha256": study["network_sha256"]},
                         "units": {"mass_flow": "kg/s"},
                         "status": status, "accepted_step_count": len(times), "last_accepted_time_s": last, "accepted_steps": steps}}
    return export, network, study, browser, list(times)


class Service(unittest.TestCase):
    def test_signed_flow_and_remote_fuel_for_all_29_by_288(self):
        source = those_steps(TIMES)
        report = verify_service(*source)
        self.assertEqual(report["covered"], 8352)
        self.assertEqual(report["complete_instants"], 288)
        self.assertLess(report["worst"][0], 1e-12)
        source[0]["result"]["accepted_steps"][2]["outlet_mass_flow_kg_s"]["sink_7"] -= .05
        error, sink, time = verify_service(*source)["worst"]
        self.assertAlmostEqual(error, .05)
        self.assertEqual((sink, time), ("sink_7", 900))

    def test_missing_port_is_not_a_zero_and_refusal_has_no_maximum(self):
        source = those_steps(TIMES)
        step = source[0]["result"]["accepted_steps"][0]
        del step["inlet_mass_flow_kg_s"]["sink_1"]
        del step["compressor_stations"]["cs"]
        report = verify_service(*source)
        self.assertEqual(report["covered"], 8350)
        self.assertEqual(report["complete_instants"], 287)
        self.assertEqual(verify_service(*those_steps(())), {"covered": 0, "complete_instants": 0, "worst": None})

    def test_mixed_export_and_calendar(self):
        source = those_steps(TIMES)
        source[0]["result"]["run_id"] = "autre-calcul"
        with self.assertRaisesRegex(ValueError, "exécution archivée"):
            verify_service(*source)
        source = those_steps(TIMES)
        source[0]["result"]["accepted_steps"][0]["time_s"] = 301
        with self.assertRaisesRegex(ValueError, "instants"):
            verify_service(*source)

    def test_marker_pairs_exact_archive_and_run(self):
        rows = {"nominal": {"browser": {"run": "r40", "zip_sha256": "b" * 64}}}
        record = {"network": "GasLib-40", "variant": "nominal", "run": "r40", "zip_sha256": "b" * 64, "export_sha256": "c" * 64}
        with self.assertRaisesRegex(ValueError, "calculs différents"):
            bind_exports([record | {"run": "autre-calcul"}], rows)
        bind_exports([record], rows)
        self.assertEqual(rows["nominal"]["export_sha256"], record["export_sha256"])
        with self.assertRaisesRegex(ValueError, "dupliquée"):
            bind_exports([record], rows)


if __name__ == "__main__":
    unittest.main()
