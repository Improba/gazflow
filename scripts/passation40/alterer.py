"""Crée un ZIP de contrôle délibérément incohérent pour la recette F1."""
import argparse
from io import BytesIO
import json
from pathlib import Path
import runpy
from zipfile import ZipFile, ZIP_DEFLATED

read_archive = runpy.run_path(str(Path(__file__).resolve().parents[1] / "validate-demo-studies.py"))["archive_parts"]


def changed_duration(blob):
    parts = read_archive(blob)
    scenario = json.loads(parts["scenario.json"])
    if scenario["request"]["duration_s"] != 86400:
        raise ValueError("Une journée complète est requise")
    scenario["request"]["duration_s"] -= 1
    parts["scenario.json"] = json.dumps(scenario, ensure_ascii=False, allow_nan=False).encode()
    output = BytesIO()
    with ZipFile(output, "w", compression=ZIP_DEFLATED) as archive:
        for name, body in parts.items():
            archive.writestr(name, body)
    return output.getvalue()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("copie", type=Path)
    args = parser.parse_args()
    copy = changed_duration(args.original.read_bytes())
    with args.copie.open("xb") as file:
        file.write(copy)
