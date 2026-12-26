"""Lancer en série les journées de GasLib-4197. Exécuter dans le conteneur backend."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from controler import C05, CODES, GRIDS, HERE, LAWS, MANIFEST, check, digest, inputs


def command(binary, seeds, code, target):
    return [binary, "--nomination", f"nomination_hot_{code}.scn",
            seeds / f"i{code}.json", seeds / f"i{code}-seed.json", target,
            "-", "jour-strict", C05 / f"isolement55/{code}act.json"]


def run(binary, archive, seeds, out, codes, grids):
    # Le binaire lit ses XML dans dat, le contrôleur relit ceux de l'archive.
    for code in codes:
        inputs(archive, seeds, code)
        inputs(Path("dat"), seeds, code)
    out.mkdir(exist_ok=True)
    metadata = dict(binary=digest(binary), manifest=digest(HERE / "entrees.json"),
                    rayon=os.environ.get("RAYON_NUM_THREADS"), omp=os.environ.get("OMP_NUM_THREADS"))
    provenance = out / "lanceur.json"
    if provenance.exists():
        check(json.loads(provenance.read_text()) == metadata, "campagne ou binaire modifiés")
    else:
        check(not any(out.iterdir()), "utiliser un dossier neuf")
        with provenance.open("x") as stream:
            json.dump(metadata, stream, indent=2)
    for grid in grids:
        for code in codes:
            for law in LAWS:
                path = out / f"j{code}-{grid}-{law}.json"
                if path.exists():
                    continue
                print(path, flush=True)
                # Une interruption peut laisser un document stationnaire seul.
                with tempfile.TemporaryDirectory(dir=out) as tmp:
                    target = Path(tmp) / path.name
                    subprocess.run(command(binary, seeds, code, target), check=True,
                                   env=dict(os.environ, STOCKAGE=law, PAS_MAX=str(grid)))
                    doc = json.loads(target.read_bytes())
                    day = doc.get("day", {})
                    check(doc["nomination"] == MANIFEST[code]["nomination"], "nomination")
                    check("refusal" in doc or any(k in day for k in
                          ("report", "refusal", "initializer_refusal")), "sortie incomplète")
                    # Ne jamais écraser une trajectoire terminée, même en cas de refus.
                    os.link(target, path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("archive", type=Path)
    parser.add_argument("seeds", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--code", choices=CODES)
    parser.add_argument("--grids", type=int, choices=range(1, 5), default=4)
    args = parser.parse_args()
    run(args.binary, args.archive, args.seeds, args.out,
        [args.code] if args.code else CODES, GRIDS[:args.grids])


if __name__ == "__main__":
    sys.exit(main())
