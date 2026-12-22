"""Préparer les deux départs R08 avec le réseau d'origine et les commandes de secteur."""
from collections import defaultdict
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "nomination50"))
from continuation import BASE, DEN, FILES, FOLDER, SCN, check, interpolate
from read import corpus


def read(path):
    return json.loads(path.read_bytes())


def save(path, data):
    path.write_text(json.dumps(data, sort_keys=True, indent=2, allow_nan=False) + chr(10))


def operating_point(code):
    check(code in ("1590", "2476"), "nomination")
    commands = read(BASE / "commandes.json")
    if code == "1590":
        commands["references_pa"]["source_11"] -= 15000
    return commands


def sectors(code):
    c = operating_point(code)
    c["closed_elements"] = sorted([*c["closed_elements"], "valve_403", "valve_404"])
    c["closed_regulators"] = sorted([*c["closed_regulators"], "controlValve_1", "controlValve_89"])
    c["inlet_targets_pa"] = {"controlValve_80": 5450000}
    for number, bar in [(61, 14), (81, 20), (86, 30), (91, 11)]:
        c["targets_pa"][f"controlValve_{number}"] = bar * 100000
    return c


def seed(data):
    return {k: deepcopy(data["result"][k]) for k in ("flow", "p", "internal")}


def prepare(links, doc, commands):
    """Changer l'amorce du Newton localement, sans transformer les équations."""
    blocked = set(commands["closed_elements"])
    graph = defaultdict(list)
    for k, edge in links.items():
        if k not in blocked and not k.startswith(("controlValve_", "compressorStation_")):
            a, b = edge.get("from"), edge.get("to")
            graph[a].append(b)
            graph[b].append(a)

    def sector(start):
        seen = {start}
        queue = [start]
        for x in queue:
            for y in graph[x]:
                if y not in seen:
                    queue.append(y)
                    seen.add(y)
        return seen

    s = seed(doc)
    for number, count in [(91, 18), (81, 98), (86, 24), (61, 50)]:
        key = f"controlValve_{number}"
        start = links[key].get("to")
        nodes = sector(start)
        check(len(nodes) == count, key)
        base = s["p"][start]
        target = float(commands["targets_pa"][key])

        def scale(p):
            return target + (p - base) * (target / base)

        for node in nodes:
            s["p"][node] = scale(s["p"][node])
        for pipe, values in s["internal"].items():
            if links[pipe].get("from") in nodes:
                s["internal"][pipe] = [scale(p) for p in values]
    # Le 2 ouvert relie cinq nœuds sans soutirage au secteur du 61.
    group = sector("innode_1")
    check(len(group) == 5, "amont du 2")
    for node in group:
        s["p"][node] = 1400000.
    for pipe, values in s["internal"].items():
        if links[pipe].get("from") in group:
            s["internal"][pipe] = [1400000.] * len(values)
    for k in [*commands["closed_elements"], *commands["closed_regulators"]]:
        s["flow"][k] = 0.
    # Valeurs initiales approximatives, jamais imposées au calcul.
    for n, q in [(81, 1.94), (85, 0), (91, 1.675), (83, 1.94),
                 (86, -doc["result"]["flow"]["valve_404"]), (2, 0), (61, .0237)]:
        s["flow"][f"controlValve_{n}"] = q
    return s


def run(archive, temporary, out, binary):
    check(not any(temporary.iterdir()) and (archive/FOLDER).resolve() != temporary.resolve(),
          "un dossier de nominations temporaire vide est requis")
    out.mkdir(exist_ok=True)
    check(not any(out.iterdir()), "utiliser un dossier de sortie neuf")
    _, links, _ = corpus(archive)
    first = (archive / SCN).read_bytes()
    check(sha256(first).hexdigest() == FILES[SCN], "référence")
    choice = read(HERE.parent / "nomination50/selection.json")["choices"][0]
    last = (archive / FOLDER / choice["name"]).read_bytes()
    check(sha256(last).hexdigest() == choice["sha256"], "nomination 1590")

    def solve(code, name, commands, guess, xml):
        filename = f"nomination_hot_{code}.scn"
        (temporary / filename).write_bytes(xml)
        cmd, initial, result = [out / (name + suffix) for suffix in
                                (".json", "-seed.json", "-res.json")]
        save(cmd, commands)
        save(initial, guess)
        subprocess.run([binary, "--nomination", filename, cmd, initial, result],
                       check=True, timeout=60)
        doc = read(result)
        check(doc["nomination"]["sha256"] == sha256(xml).hexdigest()
              and doc["adjustments"] == [] and "result" in doc, name)
        return doc

    n12 = json.loads(gzip.decompress((BASE / "amorce-n12.json.gz").read_bytes()))
    a = solve("2476", "55", read(BASE / "commandes-55.json"), n12, first)
    b = solve("2476", "inter", read(BASE / "commandes-intermediaires.json"), seed(a), first)
    previous = solve("2476", "avant2476", operating_point("2476"), seed(b), first)
    for code, xml in [("2476", first), ("1590", last)]:
        if code == "1590":
            for fraction in (128, 384, 896, DEN):
                previous = solve(code, f"rampe{fraction}", operating_point("2476"),
                                 seed(previous), interpolate(first, last, fraction))
            previous = solve(code, "avant1590", operating_point(code), seed(previous), last)
        commands = sectors(code)
        solve(code, f"z{code}", commands, prepare(links, previous, commands), xml)


if __name__ == "__main__":
    run(*map(Path, sys.argv[1:]))
