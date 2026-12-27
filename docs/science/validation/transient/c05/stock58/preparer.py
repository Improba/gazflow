"""Préparer les quatre premiers essais de pression finale sur GasLib-4197."""
import argparse
from pathlib import Path

from reglage import prepare, ref


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    for nomination in ref.CODES:
        for model in ref.LAWS:
            prepare(args.out, nomination, model)
