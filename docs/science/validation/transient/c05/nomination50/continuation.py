"""Diagnostic par continuation de la nomination, dans un montage vide et jetable."""
from decimal import Decimal
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET

from selection import FOLDER, HERE, SCN, check
from read import FILES

BASE = HERE.parent / "echelle40"
DEN = 1024
LIMIT = 22


def nodes(root):
    return {e.get("id"): e.find("{*}flow")
            for e in root.find("{*}scenario").findall("{*}node")}


def interpolate(first, last, step):
    check(0 < step <= DEN, "fraction")
    if step == DEN:
        return last
    a = nodes(ET.fromstring(first))
    tree = ET.fromstring(last)
    b = nodes(tree)
    check(a.keys() == b.keys(), "frontières")
    for key, flow in b.items():
        check(a[key].get("unit") == flow.get("unit") == "1000m_cube_per_hour", "unité")
        x, y = Decimal(a[key].get("value")), Decimal(flow.get("value"))
        flow.set("value", format(x + (y-x)*step/DEN, "f"))
    ET.register_namespace("", "http://gaslib.zib.de/Gas")
    return ET.tostring(tree, encoding="utf-8", xml_declaration=True)


def run(archive, temporary, out, binary):
    check(not any(temporary.iterdir()) and (archive/FOLDER).resolve() != temporary.resolve(),
          "monter un dossier de nominations temporaire vide")
    first = (archive / SCN).read_bytes()
    check(sha256(first).hexdigest() == FILES[SCN], "référence")
    series = json.loads((HERE / "selection.json").read_text())
    for entry in series["choices"]:
        name = entry["name"]
        last = (archive / FOLDER / name).read_bytes()
        check(sha256(last).hexdigest() == entry["sha256"], name)
        code = Path(name).stem[-4:]
        seed = json.loads((out / "2476.json").read_text())["result"]
        current, delta = 0, DEN//8
        trace = []
        for _ in range(LIMIT):
            target = min(current+delta, DEN)
            (out / "seed.json").write_text(json.dumps({k: seed[k] for k in ("p", "flow", "internal")}))
            raw = interpolate(first, last, target)
            (temporary / name).write_bytes(raw)
            path = out / (code + "_step.json")
            subprocess.run([binary, "--nomination", name, BASE / "commandes.json",
                            out / "seed.json", path, BASE / "bornes.json"], check=True, timeout=60)
            doc = json.loads(path.read_text())
            check(doc["nomination"]["sha256"] == sha256(raw).hexdigest(), "entrée interpolée")
            if "result" in doc:
                seed = doc["result"]
                reason = "converged"
                (out / (code + "_last.json")).write_bytes(path.read_bytes())
                current = target
                delta *= 2
            else:
                reason = doc["refusal"]["status"]
                delta = (target-current)//2
            trace.append([target, reason])
            print(code, target, reason, file=sys.stderr, flush=True)
            if current == DEN or not delta:
                break
        print(json.dumps(dict(code=code, trace=trace, last=current)), flush=True)


if __name__ == "__main__":
    run(*map(Path, sys.argv[1:]))
