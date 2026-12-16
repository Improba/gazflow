"""Verify an unpacked GazFlow study, or identify a read-only v2 result."""
import argparse
from datetime import datetime
from functools import lru_cache
import hashlib
import json
import math
from pathlib import Path

from jsonschema import Draft202012Validator
import yaml

HERE = Path(__file__).parent
VERSION = "gazflow-study/v1"


class ContractError(ValueError):
    """Invalid or inconsistent local study."""


def parse(raw):
    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ContractError(f"Clé en double : {key}")
            result[key] = value
        return result

    def finite(token):
        number = float(token)
        if not math.isfinite(number):
            raise ContractError(f"Nombre non fini : {token}")
        return number

    return json.loads(raw.decode("utf-8"), object_pairs_hook=unique,
                      parse_float=finite, parse_constant=finite)


def read(path):
    if path.is_symlink() or not path.is_file():
        raise ContractError(f"{path.name} doit être un fichier ordinaire")
    return path.read_bytes()


@lru_cache(maxsize=1)
def schemas():
    components = yaml.safe_load((HERE.parent / "openapi-v2.yaml").read_text())["components"]
    schema = parse((HERE / "schema.template.json").read_bytes())
    # Project the v2 request onto portable fields. The removed fields live in
    # the calendar, publication or transport, and presets must be resolved.
    request = schema["properties"]["scenario.json"]["properties"]["request"]
    fields = components["schemas"]["TransientRequest"]["properties"]
    excluded = request.pop("propertyNames")["not"]["enum"]
    request["properties"] = {k: v for k, v in fields.items() if k not in excluded}
    request["additionalProperties"] = False
    request["properties"]["closure"] = {
        "allOf": [fields["closure"], {"required": ["max_cell_length_m"]}]
    }
    Draft202012Validator.check_schema(schema)
    return schema | {"components": components}


def validate(value, ref=None):
    schema = schemas()
    if ref:
        schema = {"$ref": "#/" + ref, "$defs": schema["$defs"], "components": schema["components"]}
    error = next(Draft202012Validator(schema).iter_errors(value), None)
    if error:
        raise ContractError(f"{error.json_path} {error.message}")


def verify_dates(scenario, calendar, publication):
    datetime.strptime(scenario["start_utc"], "%Y-%m-%dT%H:%M:%SZ")
    duration = scenario["request"]["duration_s"]
    forced, accepted = calendar["output_times_s"], calendar["accepted_times_s"]
    for field in ("output_times_s", "accepted_times_s"):
        times = calendar[field]
        if any(a >= b for a, b in zip(times, times[1:])) or (times and times[-1] > duration):
            raise ContractError(f"{field} doit être croissant et dans l’horizon")
    end = accepted[-1] if accepted else 0
    if calendar["status"] == "converged" and end != duration:
        raise ContractError("Horizon incomplet pour un calcul convergé")
    required = {t for t in forced if t <= end}
    if not required.issubset(accepted):
        raise ContractError("Fin de pas imposée absente du calendrier intégré")
    expected = accepted
    if publication["output_mode"] == "requested":
        expected = [t for t in accepted if t in required or t == duration]
    if publication["status"] == "failed":
        count = len(publication["times_s"])
        if count >= len(expected):
            raise ContractError("Aucune publication manquante malgré l’échec déclaré")
        expected = expected[:count]
    if publication["times_s"] != expected:
        raise ContractError("La publication ne correspond pas aux pas acceptés")


def identity(*digests):
    return hashlib.sha256(("\n".join((VERSION, *digests)) + "\n").encode("ascii")).hexdigest()


def check(path):
    """Validate metadata and file integrity. Does not execute a study."""
    if path.is_file():
        data = parse(read(path))
        validate(data, "components/schemas/ExportV2")
        return {"schema_version": "gazflow-export/v2", "replayable": False}
    manifest = parse(read(path / "manifest.json"))
    validate(manifest, "$defs/manifest")
    hashes = manifest["sha256"]
    files = {"manifest.json": manifest}
    for name, digest in hashes.items():
        raw = read(path / name)
        if hashlib.sha256(raw).hexdigest() != digest:
            raise ContractError(f"{name} : empreinte SHA-256 incorrecte")
        files[name] = parse(raw)
    validate(files)
    scenario, calendar = files["scenario.json"], files["calendar.json"]
    publication = files["publication.json"]
    verify_dates(scenario, calendar, publication)
    case = identity(hashes["network.json"], hashes["scenario.json"])
    calculation = identity(case, hashes["engine.json"], hashes["calendar.json"])
    return dict(schema_version=VERSION, status=calendar["status"], publication_status=publication["status"],
                accepted_steps=len(calendar["accepted_times_s"]), published_steps=len(publication["times_s"]),
                scenario_sha256=case, calculation_sha256=calculation,
                publication_sha256=identity(calculation, hashes["publication.json"]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("path", type=Path, nargs="?")
    group.add_argument("--schema", action="store_true", help="Export the resolved JSON Schema")
    args = parser.parse_args()
    try:
        print(json.dumps(schemas() if args.schema else check(args.path), indent=2))
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")
