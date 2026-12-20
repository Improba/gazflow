from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from audit_cost import compare, JOULES_PER_MWH


class CostTest(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.path = Path(scratch.name)
        self.protocol = self.path / "protocol.json"
        self.protocol.write_text(json.dumps(dict(
            schema="gazflow-582-compression-day/v1", network_sha256="network", adaptive=False,
            integrator="implicit_euler", step_s=300, steps=2, horizon_s=600, limits=dict(
                independent_day_balance_kg=1e-4, daily_delivery_error_kg=1e-4,
                terminal_inventory_delta_kg=1, flow_kg_s=1e-6,
                absolute_cumulative_solver_balance_kg=1e-7))))
        self.sha = sha256(self.protocol.read_bytes()).hexdigest()
        self.hold_sha = None
        self.hold = self.make_day("hold")
        self.redistribute = self.make_day("redistribute")

    def make_day(self, trial, alter_sample=None, alter_audit=None):
        fuel, change = (1, 0) if trial == "hold" else (1.25, 0.6)
        shaft, pci = 5e6, 48e6
        supply = 19 + fuel + change / 600
        stamp = dict(network_sha256="network", boundaries_sha256=trial)
        header = dict(event="initial", trial=trial, protocol_sha256=self.sha,
                      stamp=stamp, steady_transcript_sha256="reference")
        samples = []
        for i in range(1, 3):
            sink_a = 9 if trial == "hold" else 6 + 2 * i
            station = dict(mode="compression", configuration_id="config_2", violated_limits=[],
                           fuel_kg_s=fuel, m_in_kg_s=64, m_out_kg_s=64-fuel,
                           drives=[dict(drive_id="drive_1", electrical_input_w=0, fuel_kg_s=fuel,
                                        shaft_power_w=shaft, input_power_w=fuel*pci,
                                        net_calorific_value_j_kg=pci)])
            sample = dict(event="sample", time_s=i*300, detailed=True, integrator="implicit_euler",
                          station=station, linepack_kg=100 + i*change/2, cumulative_error_kg=0,
                          injections=dict(source_28=supply, sink_109=-sink_a, sink_122=sink_a-19))
            if alter_sample:
                alter_sample(i, sample)
            samples.append(sample)
        end = dict(event="complete", steps=2, stages=2, rejected=0, reductions=[])
        lines = [(json.dumps(record) + "\n").encode() for record in [header, *samples, end]]
        raw = b"".join(lines)
        journal = self.path / (trial + ".jsonl")
        journal.write_bytes(raw)
        digest = sha256(raw).hexdigest()
        audit = dict(trial=trial, protocol_sha256=self.sha, accepted=True, failures=[],
                     stamp=stamp, source_sha256="reference", journal_sha256=digest, steps=2,
                     samples_sha256=sha256(b"".join(lines[1:-1])).hexdigest(),
                     initial_equilibrium=dict(is_equilibrium=True), reductions=[], solver_balance_kg=0,
                     initial_kg=100, final_kg=100+change, change_kg=change,
                     target_kg=11400, delivery_kg=11400, max_delivery_error_per_sink_kg=0,
                     fuel_kg=fuel*600, shaft_mwh=shaft*600/JOULES_PER_MWH,
                     drive_input_mwh=fuel*pci*600/JOULES_PER_MWH, supply_kg=supply*600)
        if trial == "hold":
            self.hold_sha = digest
        else:
            audit["hold_sha256"] = self.hold_sha
        if alter_audit:
            alter_audit(audit)
        audit_path = self.path / (trial + ".audit.json")
        audit_path.write_text(json.dumps(audit))
        return journal, audit_path

    def compare(self, price=0.50):
        return compare(self.protocol, self.hold, self.redistribute, price)

    def test_right_rectangles_and_no_duplicate_fuel(self):
        report = self.compare()
        self.assertAlmostEqual(report["hold"]["fuel_kg"], 600)
        self.assertAlmostEqual(report["hold"]["shaft_mwh"], 5e6*600/JOULES_PER_MWH)
        delta = report["redistribute_minus_hold"]
        self.assertAlmostEqual(delta["gas_purchase_eur"], 75.3)
        self.assertAlmostEqual(delta["closing_stock_change_eur"], 0.3)
        self.assertAlmostEqual(delta["gas_net_of_stock_eur"], 75)
        self.assertAlmostEqual(delta["fuel_part_eur"], 75)

    def test_preceding_audit_refused(self):
        self.make_day("redistribute", alter_audit=lambda audit: audit.update(accepted=False))
        with self.assertRaisesRegex(ValueError, "audit hydraulique refusé"):
            self.compare()

    def test_solver_residual_refused_even_when_external_mass_balance_closes(self):
        self.make_day("redistribute",
                      alter_sample=lambda i, sample: sample.update(cumulative_error_kg=1.1e-7),
                      alter_audit=lambda audit: audit.update(solver_balance_kg=1.1e-7))
        with self.assertRaisesRegex(ValueError, "recette transitoire"):
            self.compare()

    def test_unrelated_audit_and_hold_refused(self):
        self.make_day("redistribute", alter_audit=lambda audit: audit.update(hold_sha256="other"))
        with self.assertRaisesRegex(ValueError, "référence"):
            self.compare()
        self.make_day("redistribute", alter_audit=lambda audit: audit.update(samples_sha256="other"))
        with self.assertRaisesRegex(ValueError, "empreinte"):
            self.compare()

    def test_bad_grid_and_electric_input_refused(self):
        self.make_day("redistribute", alter_sample=lambda i, sample: sample.update(time_s=0))
        with self.assertRaisesRegex(ValueError, "pas attendu"):
            self.compare()
        self.make_day("redistribute", alter_sample=lambda i, sample:
                      sample["station"]["drives"][0].update(electrical_input_w=10))
        with self.assertRaisesRegex(ValueError, "entraînement au gaz uniquement"):
            self.compare()

    def test_aggregate_served_does_not_replace_each_client(self):
        self.make_day("redistribute", alter_sample=lambda i, sample:
                      sample["injections"].update(sink_109=-11, sink_122=-8))
        with self.assertRaisesRegex(ValueError, "service sink_109"):
            self.compare()

    def test_rejects_bad_price_or_open_mass_balance(self):
        for price in (-1, float("nan")):
            with self.assertRaisesRegex(ValueError, "prix fictif"):
                self.compare(price)
        self.make_day("redistribute", alter_audit=lambda audit: audit.update(final_kg=100.8, change_kg=0.8),
                      alter_sample=lambda i, sample: sample.update(linepack_kg=100+i*0.4))
        with self.assertRaisesRegex(ValueError, "bilan externe"):
            self.compare()


if __name__ == "__main__":
    unittest.main()
