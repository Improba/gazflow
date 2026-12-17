"""Portable synthetic tests, no network simulation or saved GazFlow result."""
from copy import deepcopy
from io import BytesIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import f1_station40 as audit
from test_service40 import those_steps
from reference40 import Map, RT, STATION, NETWORK


def encode(obj):
    return json.dumps(obj, sort_keys=True).encode()


def archive(request, network):
    pieces = {"network.json": network, "scenario.json": {"request": request}, "engine.json": {},
              "calendar.json": {"status": "converged", "accepted_times_s": audit.TIMES},
              "publication.json": {"output_mode": "all_steps", "status": "complete",
                                   "times_s": audit.TIMES}}
    data = BytesIO()
    with ZipFile(data, "w") as z:
        for name, obj in pieces.items():
            z.writestr(name, encode(obj))
        z.writestr("manifest.json", encode({"schema_version": "gazflow-study/v1",
                  "sha256": {k: audit.digest(encode(v)) for k, v in pieces.items()}}))
    return data.getvalue()


MAP = Map(10., (20., 0., 0.), (.8, 0., 0.), (0., 2., 0.), 800., (25., 0., 0.), (10., 0., 0.))
FUEL = 10/1001
OUT = 5e6*(1 + 20000*(3/13)/RT)**(13/3)


def step(t):
    return dict(time_s=t, pressure_pa_abs={"source_3": 5e6, "innode_4": OUT},
                inlet_mass_flow_kg_s={STATION: 10.}, outlet_mass_flow_kg_s={STATION: 10-FUEL},
                compressor_stations={STATION: dict(
                    mode="compression", configuration_id="config_1", active_equation="setpoint",
                    setpoint=dict(quantity="speed_per_s", machine_id="compressor_4", value=7000/60),
                    violated_limits=[], fuel_node_id=None, recycle_kg_s=0.,
                    fuel_kg_s=FUEL, m_in_kg_s=10., m_out_kg_s=10-FUEL,
                    machines=[dict(machine_id="compressor_4", speed_per_s=7000/60,
                                   inlet_pressure_pa_abs=5e6, outlet_pressure_pa_abs=OUT,
                                   mass_flow_kg_s=10-FUEL)],
                    drives=[dict(drive_id="drive_4", fuel_kg_s=FUEL)] )}, linepack_kg=72.)


def example(root, mutate=None):
    studies, lines, profiles = [], [], {}
    pack = audit.ORIGINAL
    for size in (11, 40, 135):
        for v in ("nominal", "peak", "outage"):
            network = f"GasLib-{size}"
            run = network+"-"+v
            day = dict(schema_version="gazflow-active-day/v1", network=network, run=run,
                       variant=v, file_sha256=pack, zip_sha256=audit.digest(run.encode()),
                       network_sha256=NETWORK if size == 40 else audit.digest(network.encode()),
                       steps=288, time_s=86400, status="converged", equilibrium=True,
                       linepack_kg=72., issues=[])
            if size == 40:
                export, grid, study, _, _ = those_steps(audit.TIMES)
                series = export["result"]["accepted_steps"]
                for sample in series:
                    physical = step(sample["time_s"])
                    for field in ("compressor_stations", "inlet_mass_flow_kg_s", "outlet_mass_flow_kg_s"):
                        physical[field].update(sample[field])
                    sample.update(physical)
                model = dict(eos="ideal_gas", quality=False, thermal=False)
                solver = dict(relative_tolerance=1e-8, integrator="tr_bdf2")
                req = dict(model_options=model, solver_options=solver, duration_s=86400,
                           closure=deepcopy(audit.CLOSURE), initial=dict(method="steady", conditions={"v":v}),
                           boundary_profiles=study["boundary_profiles"])
                profiles[v] = audit.profile_hash(req)
                data = archive(req, grid)
                day["zip_sha256"] = audit.digest(data)
                (root/(day["zip_sha256"]+".zip")).write_bytes(data)
                result = dict(status="converged", units=export["result"]["units"], run_id=run, accepted_step_count=288,
                              accepted_steps=series, output_mode="all_steps",
                              last_accepted_time_s=86400, initial_equilibrium={"is_equilibrium": True},
                              model_stamp=dict(network_sha256=NETWORK, boundaries_sha256=audit.digest(v.encode()),
                                               model_options=model, solver_options=solver, eos_evaluation="direct"))
                if mutate and v == "peak":
                    mutate(result)
                data = encode(dict(kind="transient", schema_version="gazflow-export/v2",
                                   network_id=network, result=result))
                sha = audit.digest(data)
                (root/(sha+".json")).write_bytes(data)
                lines.append("F1-EXPORT "+json.dumps(dict(network=network, variant=v, run=run,
                             zip_sha256=day["zip_sha256"], export_sha256=sha)))
            lines.append(json.dumps(day))
            studies.append(dict(network=network, variant=v, browser=day, differences=[], reference_issues=[]))
    lines.append("F1-COMPLETE "+pack)
    log = ("\n".join(lines)+"\n").encode()
    report = dict(schema_version="gazflow-f1-report/v1", studies=studies, file_sha256=pack,
                  log_sha256={"browser": audit.digest(log)}, all_checks_passed=False)
    return report, log, profiles


class Reader(unittest.TestCase):
    def test_complete_run_with_one_physical_failure(self):
        def faulty(r):
            r["accepted_steps"][76]["outlet_mass_flow_kg_s"][STATION] += .01

        with TemporaryDirectory() as d:
            root = Path(d)
            report, log, profiles = example(root, faulty)
            with patch.dict(audit.PROFILES, profiles):
                summary = audit.audit(report, log, root, MAP)
            self.assertEqual(summary["status"], "failed")
            self.assertEqual(summary["checked_steps"], 864)
            peak = summary["studies"]["peak"]
            self.assertEqual(peak["failed_steps"], 1)
            self.assertEqual(peak["first_failure"], {"time_s": 23100, "issues": ["outlet_kg_s"]})

    def test_reject_crossed_or_incomplete_exports_even_with_valid_digests(self):
        for mutate in (lambda r: r.update(run_id="GasLib-40-nominal"),
                       lambda r: r["accepted_steps"][70].update(time_s=21000),
                       lambda r: r["model_stamp"].update(network_sha256="b"*64),
                       lambda r: r["accepted_steps"].pop()):
            with TemporaryDirectory() as d:
                root = Path(d)
                report, log, profiles = example(root, mutate)
                with patch.dict(audit.PROFILES, profiles), self.assertRaises(audit.Incomplete):
                    audit.audit(report, log, root, MAP)

    def test_reject_changed_zip_or_profile(self):
        with TemporaryDirectory() as d:
            root = Path(d)
            report, log, profiles = example(root)
            with self.assertRaises(audit.Incomplete):
                audit.audit(report, log, root, MAP)
            next(root.glob("*.zip")).write_bytes(b"changed")
            with patch.dict(audit.PROFILES, profiles), self.assertRaises(audit.Incomplete):
                audit.audit(report, log, root, MAP)

    def test_digest_calendar_and_complete_coverage(self):
        with TemporaryDirectory() as d:
            root = Path(d)
            report, log, profiles = example(root)
            with patch.dict(audit.PROFILES, profiles):
                summary = audit.audit(report, log, root, MAP)
                self.assertEqual(summary["checked_steps"], 864)
                self.assertEqual(summary["status"], "passed")
                with self.assertRaises(audit.Incomplete):
                    audit.audit(report, log+b" ", root, MAP)
                bad = deepcopy(report)
                bad["studies"][3]["browser"]["run"] = "alien"
                with self.assertRaises(audit.Incomplete):
                    audit.audit(bad, log, root, MAP)
                next(root.glob("*.json")).write_bytes(b"{}")
                with self.assertRaises(audit.Incomplete):
                    audit.audit(report, log, root, MAP)

    def test_customer_shortfall_fails_despite_correct_compression(self):
        def shortfall(result):
            result["accepted_steps"][137]["outlet_mass_flow_kg_s"]["sink_9"] -= 0.1
        with TemporaryDirectory() as d:
            root = Path(d)
            report, log, profiles = example(root, shortfall)
            with patch.dict(audit.PROFILES, profiles):
                summary = audit.audit(report, log, root, MAP)
            self.assertEqual(summary["status"], "failed")
            peak = summary["studies"]["peak"]
            self.assertEqual(peak["failed_steps"], 0)
            self.assertEqual(peak["service"]["worst"]["node"], "sink_9")
            self.assertEqual(peak["service"]["worst"]["time_s"], 41400)

    def test_missing_service_data_is_incomplete(self):
        def missing(result):
            del result["accepted_steps"][3]["outlet_mass_flow_kg_s"]["sink_7"]
        with TemporaryDirectory() as d:
            root = Path(d)
            report, log, profiles = example(root, missing)
            with patch.dict(audit.PROFILES, profiles), self.assertRaisesRegex(audit.Incomplete, "soutirages"):
                audit.audit(report, log, root, MAP)

    def test_incomplete_if_missing_or_reordered(self):
        s = step(600)
        with self.assertRaises(audit.Incomplete):
            audit.check_step(s, 300, MAP)
        del s["compressor_stations"]
        with self.assertRaises(audit.Incomplete):
            audit.check_step(s, 600, MAP)

    def test_physical_failures_are_distinct(self):
        for field, value in (("mode", "bypass"), ("m_out_kg_s", 10.), ("fuel_kg_s", .00001)):
            s = step(300)
            s["compressor_stations"][STATION][field] = value
            self.assertTrue(audit.check_step(s, 300, MAP)[1])
        s = step(300)
        s["pressure_pa_abs"]["innode_4"] += 1.01
        self.assertTrue(audit.check_step(s, 300, MAP)[1])
        s = step(300)
        s["compressor_stations"][STATION]["machines"][0]["speed_per_s"] *= .99
        self.assertTrue(audit.check_step(s, 300, MAP)[1])
