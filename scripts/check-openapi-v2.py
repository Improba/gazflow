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
    print(f"OpenAPI {spec['openapi']} valid, steady request and response contracts checked")


if __name__ == "__main__":
    main()
