"""Read neutral cases and write content-addressed oracle results."""

import argparse
import datetime
import hashlib
import json
from pathlib import Path


def load_case(path):
    data = path.read_bytes()
    case = json.loads(data)
    if case["schema"] != "validation-case/v1":
        raise ValueError(f"unsupported case schema: {case['schema']}")
    return case, hashlib.sha256(data).hexdigest()


def cli():
    parser = argparse.ArgumentParser()
    parser.add_argument("case", type=Path)
    parser.add_argument("--generated-on", type=datetime.date.fromisoformat, required=True)
    return parser.parse_args()


def output(case, digest, tool, version, date, command, results):
    return {
        "schema": "validation-output/v1",
        "case_id": case["id"],
        "provenance": {
            "tool": tool,
            "version": version,
            "generated_on": date.isoformat(),
            "command": command,
            "input_sha256": digest,
        },
        "results": results,
    }


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, allow_nan=False) + "\n", encoding="utf-8")
