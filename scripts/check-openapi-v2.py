#!/usr/bin/env python3
"""Check the OpenAPI v2 document and representative solver contracts inside Docker."""
import json
from pathlib import Path

import yaml
from jsonschema import Draft202012Validator
from openapi_spec_validator import validate

CONTRACTS = Path(__file__).resolve().parents[1] / "docs" / "contracts"


def main():
    spec = yaml.safe_load((CONTRACTS / "openapi-v2.yaml").read_text())
    validate(spec)
    examples = json.loads((CONTRACTS / "v2" / "steady-examples.json").read_text())
    request = examples["explicit_request"]
    short = {key: request[key] for key in ("network_id", "conditions")}
    preset = short | {"preset": "isothermal-ground"}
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

    for name, body, valid in [
        ("explicit", request, True), ("preset", preset, True),
        ("ambiguous", request | {"preset": "a"}, False),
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
        "network_id": request["network_id"], "preset": "isothermal-ground", "duration_s": 60,
        "initial": {"method": "steady", "conditions": request["conditions"]},
        "boundary_profiles": {}, "delivery": "stream",
    }
    check("TransientRequest", "steady initial state", transient, True)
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
    check("TransientResponse", "energy missing in stored steps", common | {
        "status": "converged", "model_stamp": quality["model_stamp"], "accepted_steps": [step]}, False)
    print(f"OpenAPI {spec['openapi']} valid, steady, transient and stream contracts checked")


if __name__ == "__main__":
    main()
