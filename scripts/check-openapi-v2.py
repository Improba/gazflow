#!/usr/bin/env python3
"""Check the OpenAPI v2 document and representative solver contracts inside Docker."""
import argparse
import json
from pathlib import Path

import yaml
from jsonschema import Draft202012Validator
from openapi_spec_validator import validate

CONTRACTS = Path(__file__).resolve().parents[1] / "docs" / "contracts"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--http-examples", type=Path)
    args = parser.parse_args()
    spec = yaml.safe_load((CONTRACTS / "openapi-v2.yaml").read_text())
    validate(spec)
    examples = json.loads((CONTRACTS / "v2" / "steady-examples.json").read_text())
    request = examples["explicit_request"]
    short = {key: request[key] for key in ("network_id", "conditions")}
    preset = short | {"preset": "gaz_h"}
    response = examples["converged_response"]
    common = {key: response[key] for key in ("model_stamp", "run_id", "units")}
    error = common | {"status": "ill_posed", "reason": "missing pressure anchor", "objects": ["isolated"]}

    def with_model(**settings):
        stamp = response["model_stamp"]
        return response | {"model_stamp": stamp | {"model_options": stamp["model_options"] | settings}}

    def check(schema_name, name, body, valid):
        schema = {"$ref": "#/components/schemas/" + schema_name, "components": spec["components"]}
        errors = list(Draft202012Validator(schema).iter_errors(body))
        if (not errors) != valid:
            raise ValueError(f"{name}: {[e.message for e in errors] or 'accepted unexpectedly'}")

    diagnostic = response["report"] | {"worst_residual": {"value": -8.38, "unit": "kg/s", "scaled_magnitude": 1.0}}
    check("ConvergenceReport", "signed mass residual", diagnostic, True)
    check("ConvergenceReport", "residual without units", diagnostic | {"worst_residual": {"value": -8.38}}, False)
    station = {"command": "in_service", "configuration_id": "series",
               "setpoint": {"quantity": "outlet_pressure_pa_abs", "value": 5e6}}
    check("StationControl", "discharge setpoint", station, True)
    simple = station | {"command": "simplified", "model": {"kind": "free"}}
    check("StationControl", "ideal aggregate", simple, True)
    check("StationControl", "no implicit fuel or machine settings", simple | {"fuel_lhv_j_kg": 5e7}, False)
    check("StationControl", "aggregate has no speed", simple | {
        "setpoint": {"quantity": "speed_per_s", "machine_id": "shaft", "value": 60}}, False)
    check("SimplifiedStationModel", "generic needs an envelope", {"kind": "generic", "adiabatic_efficiency": 0.8}, False)
    check("StationControl", "speed requires a machine", station | {
        "setpoint": {"quantity": "speed_per_s", "value": 60}}, False)
    check("StationControl", "bypass takes no pressure setpoint", station | {"command": "forced_bypass"}, False)
    check("Boundaries", "explicit directional bypass", {"pressure_pa_abs": {"source": 5e6},
          "stations": {"cs": {"command": "forced_bypass"}}, "bypass_directions": {"cs": "backward"}}, True)
    check("StationMargin", "signed surge margin", {"equation": "surge", "subject": "unit",
          "value_si": -0.5, "scale_si": 2, "unit": "cubic_meter_per_second"}, True)
    for name, body, valid in [
        ("explicit", request, True), ("preset", preset, True),
        ("ambiguous", request | {"preset": "a"}, False),
        ("preset plus closure", preset | {"closure": request["closure"]}, False),
        ("preset plus two explicit options", preset | {k: request[k] for k in ("model_options", "solver_options")}, False),
        ("missing solver options", short | {"model_options": request["model_options"]}, False),
        ("missing pressure", preset | {"conditions": {"pressure_pa_abs": {}}}, False),
    ]:
        check("SteadyRequest", name, body, valid)
    quality = with_model(quality=True)
    for name, body, valid in [
        ("converged", response, True), ("ill posed", error, True),
        ("not converged", common | {"status": "not_converged", "reason": "iteration limit",
                                    "report": response["report"] | {"scaled_residual": 0.3}}, True),
        ("unverified values", error | {"values": response["values"]}, False),
        ("gauge units", response | {"units": response["units"] | {"pressure_basis": "gauge"}}, False),
        ("missing energy", quality, False),
        ("energy computed", quality | {"units": response["units"] | {"energy_flow": "W"},
                                       "values": response["values"] | {"energy_flow_w": {}}}, True),
        ("missing thermal result", with_model(thermal=True), False),
    ]:
        check("SteadyResponse", name, body, valid)
    transient = {
        "network_id": request["network_id"], "preset": "gaz_h", "duration_s": 60,
        "initial": {"method": "steady", "conditions": request["conditions"]},
        "boundary_profiles": {}, "delivery": "stream",
    }
    check("JobSubmission", "batch campaign", {"id": "j-01", "request": transient | {"delivery": "batch"}}, True)
    check("JobSubmission", "campaign stream", {"id": "j-01", "request": transient}, False)
    check("JobSubmission", "invalid key", {"id": "../j", "request": transient | {"delivery": "batch"}}, False)
    check("TransientRequest", "steady initial state", transient, True)
    portable = {key: value for key, value in transient.items() if key not in {"network_id", "delivery"}}
    study_match = {"expected_network_sha256": "a" * 64, "candidates": [portable]}
    check("StudyMatchRequest", "portable archived study comparison", study_match, True)
    check("StudyMatchRequest", "comparison excludes live network id",
          study_match | {"candidates": [portable | {"network_id": transient["network_id"]}]}, False)
    check("StudyMatchRequest", "at most three candidates", study_match | {"candidates": [portable] * 4}, False)
    for field, value in [("output_times_s", [-1]), ("output_mode", "partial"),
                         ("duration_s", 86401), ("calendar_origin", None),
                         ("model_options", {}), ("unknown", 1),
                         ("boundary_profiles", {"mass_injection_kg_s": {"sink": 42}})]:
        check("StudyMatchRequest", f"invalid portable field {field}",
              study_match | {"candidates": [portable | {field: value}]}, False)
    check("StudyMatchRequest", "optional pressure table", study_match | {"candidates": [portable | {"gerg_isothermal_table": True}]}, True)
    candidate_schema = spec["components"]["schemas"]["StudyMatchCandidate"]
    transient_schema = spec["components"]["schemas"]["TransientRequest"]
    if candidate_schema["properties"].keys() != transient_schema["properties"].keys() - {
        "network_id", "delivery", "calendar_origin"
    }:
        raise ValueError("portable fields differ from the transient request")
    check("StudyMatchReport", "ambiguous candidates are distinct positions", {
        "network_sha256": "a" * 64, "matches": [0, 1],
    }, True)
    bounded = {"max_parcels_per_pipe": 24, "mole_fraction_bin_width": 0.01,
               "protected_mole_fractions": {"hydrogen": [0.205]}}
    check("TransientRequest", "explicit bounded parcel transport",
          transient | {"parcel_reduction": bounded}, True)
    check("TransientRequest", "zero parcel capacity",
          transient | {"parcel_reduction": bounded | {"max_parcels_per_pipe": 0}}, False)
    check("ParcelReduction", "unknown protected constituent",
          bounded | {"protected_mole_fractions": {"nitric_oxide": [0.2]}}, False)

    check("RadialPipe", "incomplete radial parameters", {"soil_outer_radius_m": 1.0}, False)
    check("InjectionConditioner", "negative heating power", {
        "target_temperature_k": 288, "max_heating_w": -1, "max_cooling_w": 0}, False)
    audit = {"injection_nodes": ["entry"], "delivery_nodes": {"exit": {"maximum_hydrogen_mole_fraction": 0.2}}}
    check("TransientRequest", "gas quality audit", transient | {"delivery_audit": audit}, True)
    check("DeliveryAuditInput", "empty targets", audit | {"delivery_nodes": {}}, False)
    check("HydrogenLimits", "forbid per cent", {"maximum_hydrogen_mole_fraction": 20}, False)
    check("TransientRequest", "final state only", transient | {"output_mode": "requested"}, True)
    check("TransientRequest", "unknown output mode", transient | {"output_mode": "other"}, False)
    check("TransientRequest", "event missing its new setpoint", transient | {
        "events": [{"time_s": 20, "element_id": "r", "action": "regulate"}]}, False)
    step = {"time_s": 0, "pressure_pa_abs": {"source": 1e5}, "linepack_kg": 1,
            "inlet_mass_flow_kg_s": {}, "outlet_mass_flow_kg_s": {},
            "inlet_normal_flow_m3_s": {}, "outlet_normal_flow_m3_s": {}}
    header = common | {"status": "step_accepted"}
    check("StreamMessage", "accepted step", header | {"step": step}, True)
    check("StreamMessage", "partial step", header | {"step": {"time_s": 1}}, False)
    check("StreamMessage", "failed before any step", common | {
        "status": "ill_posed", "last_accepted_time_s": None, "reason": "invalid initial state"}, True)
    check("TransientResponse", "aborted after one step", common | {
        "status": "not_converged", "accepted_steps": [step], "reason": "step rejected"}, True)
    observed = {"complete": 1, "partial": 0, "missing": 0}
    missing = {"min": None, "max": None, "coverage": observed | {"complete": 0, "missing": 1}}
    node_max = {"time_s": 1, "location": {"node": "source"}, "value": 105}
    hydraulic = dict.fromkeys((
        "node_pressure_pa_abs", "element_inlet_flow_kg_s", "pipe_pressure_pa_abs", "pipe_flow_kg_s",
        "pipe_outlet_flow_kg_s", "linepack_kg",
    ), missing) | {"node_pressure_pa_abs": {"min": node_max, "max": node_max, "coverage": observed}}
    balance = {
        "initial_time_s": 0, "requested_end_s": 6, "last_accepted_time_s": 1, "accepted_steps": 1,
        "initial": hydraulic, "accepted": hydraulic,
        "residual": {"signed_kg": -2, "absolute_kg": 2, "coverage": observed},
        "station_outlet_flow_kg_s": missing, "station_margin": missing,
    }
    batch = common | {"status": "not_converged", "accepted_steps": [], "reason": "step rejected"}
    terminal = common | {"status": "not_converged", "last_accepted_time_s": 1, "reason": "step rejected"}
    check("TransientResponse", "accepted but unpublished steps", batch | {"summary": balance}, True)
    check("StreamMessage", "final summary", terminal | {"summary": balance}, True)
    check("StreamMessage", "summary on a step frame", header | {"step": step, "summary": balance}, False)
    departure = {"is_equilibrium": False, "scaled_residual": 0.001,
                 "relative_mass_imbalance": 0, "max_relative_pressure_mismatch": 0,
                 "max_relative_density_mismatch": 0}
    check("TransientResponse", "departure in a completed calculation",
          common | {"status": "converged", "accepted_steps": [step], "initial_equilibrium": departure}, True)
    check("StreamMessage", "departure on the terminal frame",
          common | {"status": "converged", "last_accepted_time_s": 1, "initial_equilibrium": departure}, True)
    check("StreamMessage", "departure on an intermediate step",
          header | {"step": step, "initial_equilibrium": departure}, False)
    check("InitialEquilibrium", "verdict only", {"is_equilibrium": True}, False)
    check("InitialEquilibrium", "negative relative mass error", departure | {"relative_mass_imbalance": -1}, False)
    interval = {"event_id": "low-p", "start_time_s": 0.5, "end_time_s": 1,
                "reason": "time_tolerance"}
    monitor = {"status": "unresolved", "unresolved_intervals": [interval]}
    check("TransientResponse", "unresolved conditional event", batch | {"conditional_monitoring": monitor}, True)
    check("StreamMessage", "final conditional monitoring", terminal | {"conditional_monitoring": monitor}, True)
    check("StreamMessage", "monitoring on an intermediate step",
          header | {"step": step, "conditional_monitoring": monitor}, False)
    check("ConditionalMonitoring", "unresolved without interval", monitor | {"unresolved_intervals": []}, False)
    check("ConditionalMonitoring", "sampled with unresolved interval", monitor | {"status": "sampled"}, False)
    check("TransientResponse", "null summary", batch | {"summary": None}, False)
    check("TransientResponse", "negative absolute residual", batch | {
        "summary": balance | {"residual": balance["residual"] | {"absolute_kg": -2}}}, False)
    limit = {"configuration_id": "one", "equation": "maximum_outlet_pressure", "subject": None, "unit": "pascal"}
    check("TransientBalanceLocation", "limit location", {"station_limit": {"station": "CS1"} | limit}, True)
    record = limit | {"min_si": -8, "scale_si": 1e5, "time_s": 1, "observed_steps": 1,
                      "active_steps": 0, "violated_steps": 1, "first_violation_s": 1}
    check("StationLimitSummary", "station violation", record, True)
    check("StationLimitSummary", "invalid margin scale", record | {"scale_si": 0}, False)
    check("StationLimitSummary", "invalid margin unit", record | {"unit": "bar"}, False)
    check("TransientBalanceLocation", "element inlet location", {"element_inlet": "station"}, True)
    check("TransientBalanceLocation", "pipe endpoint location", {
        "pipe_point": {"pipe_id": "pipe", "point_index": 0}}, True)
    check("TransientBalanceLocation", "network location", "network", True)
    check("TransientBalanceLocation", "ambiguous location", {"node": "source", "element_inlet": "pipe"}, False)
    check("TransientResponse", "energy missing in stored steps", common | {
        "status": "converged", "model_stamp": quality["model_stamp"], "accepted_steps": [step]}, False)
    nomination = {"boundaries": {"source": {"mass_injection_kg_s": 1.0},
                                  "sink": {"min_mass_injection_kg_s": -1.0}},
                  "verification_pressure_node": "source", "verification_initial_pressure_pa_abs": 5e6}
    study = {"network_id": request["network_id"], "preset": "gaz_h",
             "nomination": nomination, "search": {"seed": 1, "max_starts": 3,
             "max_configurations": 10, "mass_tolerance_kg_s": 1e-8}}
    for case, kind, schema in (("steady", "steady", "SteadyRequest"), ("pointe", "nova", "NovaRequest")):
        sample = json.loads((CONTRACTS.parent / "testing" / f"calcul-{case}.json").read_text())
        if sample["schema_version"] != "gazflow-calculation/v1" or sample["kind"] != kind:
            raise ValueError(f"Unknown calculation format for {case}")
        check("Fingerprint", f"{case} network", sample["network_sha256"], True)
        check(schema, f"CLI guide {case}", sample["request"], True)
        if kind == "nova":
            check("Fingerprint", "CLI nomination", sample["request"]["nomination_sha256"], True)
            check(schema, "null nomination hash", sample["request"] | {"nomination_sha256": None}, False)
    check("NovaRequest", "fixed and bounded nomination", study, True)
    check("NovaRequest", "installed nomination", study | {
        "nomination": {"nomination_id": "nomination_jour"}}, True)
    check("NovaRequest", "ambiguous nomination", study | {
        "nomination": nomination | {"nomination_id": "nomination_jour"}}, False)
    check("NovaVerdict", "no evidence of infeasibility", {"verdict": "infeasible"}, False)
    check("NovaVerdict", "unverified feasible", {"verdict": "feasible"}, False)
    check("NovaVerdict", "search without witness", {"verdict": "not_found", "search_diagnostics": []}, True)
    check("Outage", "machine needs its station", {"kind": "machine", "id": "unit"}, False)
    fixed = {key: value for key, value in study.items() if key != "search"} | {
        "mode": "fixed_controls", "fixed_conditions": request["conditions"], "outages": [{"kind": "entry", "id": "source"}]}
    check("ContingencyRequest", "outage with frozen commands", fixed, True)
    check("ContingencyRequest", "search forbidden in fixed mode", fixed | {"search": study["search"]}, False)
    gauge = {"object_id":"source", "time":"2026-01-01T00:00:00Z", "quantity":"pressure",
             "value":1, "unit":"bar", "standard_deviation":0.1, "pressure_basis":"gauge"}
    check("Measurement", "gauge with local atmosphere", gauge | {"atmospheric_pressure_pa_abs": 101325}, True)
    check("Measurement", "gauge without atmosphere", gauge, False)
    check("CalibrationParameter", "log-positive parameter group", {"pipe_ids":["p1","p2"],
        "quantity":"roughness_m","lower":1e-6,"upper":1e-2,"initial":1e-4}, True)
    network = {"nodes": [{"kind": "entry", "id": "s", "elevation_m": 0.0},
                         {"kind": "exit", "id": "d", "elevation_m": 8.0}],
               "edges": [{"kind": "pipe", "id": "p", "from": "s", "to": "d",
                          "length_m": 100.0, "diameter_m": 0.4, "roughness_m": 1e-5}]}
    check("Network", "typed line", network, True)
    check("Network", "missing diameter", network | {"edges": [
        {k: v for k, v in network["edges"][0].items() if k != "diameter_m"}]}, False)
    check("Network", "ambiguous pressure", network | {"nodes": [
        network["nodes"][0] | {"pressure_bar": 5.0}]}, False)
    pipe = json.loads((Path(__file__).resolve().parents[1]
                       / "docs/science/validation/transient/ondes/suivi/etude.json").read_text())
    check("CharacteristicPipeStudy", "R03 isolated", pipe, True)
    for closure, valid in [
        ({"kind": "never"}, True), ({"kind": "at", "time_s": 6.75}, True),
        ({"kind": "never", "time_s": 1}, False), ({"kind": "below"}, False),
        ({"kind": "at", "time_s": 1, "outlet_pa": 2e6}, False),
    ]:
        check("CharacteristicPipeStudy", str(closure), pipe | {"closure": closure}, valid)
    check("CharacteristicPipeStudy", "isolated pipe mesh limit", pipe | {"cells": 4097}, False)
    check("CharacteristicPipeStudy", "no implicit network options", pipe | {"solver_options": {}}, False)
    for source in [[[0, 3e6], [8, 3e6, 0]], [[0, 3e6], [8, -1]]]:
        check("CharacteristicPipeStudy", "invalid source pair",
              pipe | {"pipe": pipe["pipe"] | {"source_pa": source}}, False)
    reservoir = json.loads((Path(__file__).resolve().parents[1] / "docs/science/validation/transient/reservoir-r05.json").read_text())
    check("ReservoirStudy", "R05", reservoir, True)
    check("ReservoirStudy", "missing capacity curve", reservoir | {"envelope": []}, False)
    tables = {"format": "tables", "manifest.csv": "csv", "nodes.csv": "csv", "drive_power.csv": "csv"}
    check("TablesImport", "station data", tables, True)
    check("TablesImport", "pressure origin", tables | {"inlet_pressure_review.json": "json"}, True)
    check("TablesImport", "GasLib decision is not a Tables field", tables | {"inlet_pressure_review": "json"}, False)
    check("TablesImport", "unknown filename", tables | {"../nodes.csv": "csv"}, False)
    check("TablesImport", "missing nodes", {"format": "tables", "manifest.csv": "csv"}, False)
    check("GasLibImport", "missing explicit atmosphere", {"format": "gaslib", "net": "xml"}, False)
    check("NetworkEdge", "regulator calibration", {"kind": "regulator", "id": "r", "from": "s", "to": "d",
          "open_loss": {"inlet_reference": {"source": "bench-valve-2", "mass_flow_kg_s": 0.5}}}, True)
    archive = {"schema_version": "gazflow-export/v1", "simulation": {}, "units": {},
               "results": {}, "stats": {}}
    view = {"compatibility": "modèle 0.x, non comparable", "original": archive}
    check("LegacyExportView", "archive labelled", view, True)
    check("LegacyExportView", "archive without warning", {"original": archive}, False)
    exported = {"schema_version": "gazflow-export/v2", "network_id": request["network_id"],
                "kind": "steady", "result": response}
    check("ExportV2", "stationary export", exported, True)
    check("ExportV2", "old data tagged as comparable", exported | {"result": archive}, False)
    check("ExportV2", "transient result required", exported | {"kind": "transient"}, False)
    legacy_transient = exported | {"kind": "transient", "result": batch}
    check("ExportV2", "old transient export without summary", legacy_transient, True)
    check("ExportV2", "transient export with summary", legacy_transient | {
        "result": batch | {"summary": balance}}, True)
    anonymous = {"protected": False, "actor": None, "role": None}
    check("ServiceIdentity", "local mode", anonymous, True)
    check("ServiceIdentity", "role in local mode", anonymous | {"role": "reader"}, False)
    check("ServiceIdentity", "missing identity", anonymous | {"protected": True}, False)
    actor = {"protected": True, "actor": "reviewer", "role": "validator"}
    check("ServiceIdentity", "known role", actor, True)
    check("ServiceIdentity", "unknown role", actor | {"role": "unknown"}, False)
    review = {"run_id": response["run_id"], "revision_sha256": "a" * 64, "approval": None}
    check("ReviewedRun", "pending decision", {"archive": exported, "review": review}, True)
    check("ReviewedRun", "missing reviewed result", {"review": review}, False)
    check("RunReview", "invalid digest", review | {"revision_sha256": "0" * 63}, False)
    check("ApproveRunRequest", "client cannot set actor", {
        "revision_sha256": review["revision_sha256"], "actor": "impersonated"}, False)
    if args.http_examples:
        for name, schema in {
            "review-pending": "ReviewedRun",
            "review-approved": "ReviewedRun",
            "reservoir": "ReservoirRun",
            "tube-request": "TubeStudy",
            "tube": "TubeReport",
            "vessel-request": "VesselStudy",
            "vessel": "VesselRun",
            "characteristic-pipe-request": "CharacteristicPipeStudy",
            "characteristic-pipe": "CharacteristicPipeRun",
            "tables-import": "ImportReceipt",
            "run-catalogue": "RunSummary",
            "steady-thermal-quality": "SteadyResponse",
            "steady-normal-volume": "SteadyResponse",
            "transient-thermal-quality": "TransientResponse",
            "job-submission": "JobSubmission",
            "job-status": "StudyJob",
            "job-page": "StudyBlockPage",
            "delivery-request": "TransientRequest",
            "delivery-response": "TransientResponse",
            "radial-request": "TransientRequest",
            "radial-response": "TransientResponse",
            "transient-batch": "TransientResponse",
            "transient-station": "TransientResponse",
            "transient-generic": "TransientResponse",
            "transient-requested": "TransientResponse",
            "local-transient": "LocalTransientResult",
            "transient-requested-terminal": "StreamMessage",
            "transient-ticket": "StreamTicket",
            "transient-frame": "StreamMessage",
            "transient-terminal": "StreamMessage",
            "transient-export": "ExportV2",
            "calibration": "CalibrationResponse",
            "calibration-export": "ExportV2",
            "gaslib11-workproba": "NovaResponse",
            "nomination_jour": "NovaResponse",
            "nomination_pointe": "NovaResponse",
            "nova-feasible": "NovaResponse",
            "nova-infeasible": "NovaResponse",
            "nova-comparison": "ComparisonResponse",
            "nova-capacity": "CapacityResponse",
            "contingency-fixed": "ContingencyResponse",
            "contingency-adjustable": "ContingencyResponse",
            "nova-direct-replay": "ExportV2",
        }.items():
            body = json.loads((args.http_examples / f"{name}.json").read_text())
            check(schema, f"HTTP response {name}", body, True)

    print(f"OpenAPI {spec['openapi']} valid, calculation, study, topology and export contracts checked")


if __name__ == "__main__":
    main()
