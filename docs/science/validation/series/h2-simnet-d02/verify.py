"""Verify the frozen R12 experiment. This command runs on the evaluator side only."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

from score import score

HERE = Path(__file__).resolve().parent


def check(path, expected):
    if sha256(path.read_bytes()).hexdigest() != expected:
        raise ValueError(f"SHA-256 mismatch for {path.name}")


def verify(archive, predictions):
    seal_path = HERE / "seal.json"
    seal = json.loads(seal_path.read_bytes())
    for directory, group in [(HERE, "protocol"), (archive, "inputs"), (predictions, "predictions")]:
        for filename, digest in seal[group].items():
            check(directory / filename, digest)
    truth = archive / "withheld.json"
    evidence = json.loads((HERE.parent / "h2-simnet/evidence.json").read_bytes())
    check(truth, evidence["products"]["withheld"]["sha256"])
    actual = score(predictions, truth, seal_path)
    if actual != json.loads((HERE / "verdict.json").read_bytes()):
        raise ValueError("R12 experiment differs from frozen results")
    return actual


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("predictions", type=Path)
    args = parser.parse_args()
    result = verify(args.archive, args.predictions)
    print("R12 reproduced.", file=sys.stderr)
    print(json.dumps({key: record["verdict"] for key, record in result.items()}))
