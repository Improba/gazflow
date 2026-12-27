"""Rejouer les propositions à programme figé, puis régler hors ligne la pression finale."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from reglage import BASE, actions, initial_guess, original, ref, write_once

MAX_TRIALS = 4


def secant(previous, current):
    """Deux journées complètes donnent la pente du stock en kg/Pa."""
    p, x = previous
    q, y = current
    ref.check(all(map(ref.finite, (p, x, q, y))) and (q-p)*(y-x) > 0,
              "pente de stock nulle, négative ou invalide")
    return q - y * (q - p) / (y - x)


def validate(doc, code, law, program):
    """N'accepter que la dernière pression. Les autres paramètres restent ceux du témoin."""
    manifest = ref.MANIFEST[code]
    day, stamp = doc["day"], doc["stamp"]
    ref.check(doc["nomination"] == manifest["nomination"] and doc["adjustments"] == [],
              "nomination ou limites modifiées")
    ref.check(stamp["eos_evaluation"] == "direct" and
              stamp["model_options"] == dict(ref.MANIFEST["model"], pipe_storage=law) and
              day["solver"] == ref.MANIFEST["solver"], "modèle, pas ou solveur différent")
    start = ref.fingerprint([doc[k] for k in ("conditions", "result", "bounds_density_kg_m3",
                                                "temperature_k", "nominated_reference_kg_s")]
                            + [day["initial_mass_kg"]])
    ref.check(start == BASE[code]["initial_sha256"] and
              stamp["boundaries_sha256"] == manifest["boundaries"], "départ modifié")
    ref.check("shooting" not in day and day["actions"] == program and
              program == actions(code, program[-1]["delta_pa"]), "programme modifié")
    schedule = day["schedule_sha256"]
    ref.check(len(schedule) == 64 and len(bytes.fromhex(schedule)) == 32 and
              (schedule == manifest["schedule"]) == (program == original(code)), "calendrier")
    return start


def prefix(day):
    """Comparer toutes les observations disponibles, instrumentation supplémentaire incluse."""
    steps = [step for step in day["steps"] if step["t_s"] <= 82800]
    ref.check(steps and steps[-1]["t_s"] == 82800, "23 h absente")
    return ref.fingerprint(steps)


def audit(archive, network, doc, code, law, program):
    start = validate(doc, code, law, program)
    stationary = ref.prior.stationary(archive, network, code, doc)
    ref.check(stationary["technical_pass"] and stationary["limits_checked"] == 23284,
              "stationnaire refusé")
    bounds = {n: (ref.bar(e, "pressureMin"), ref.bar(e, "pressureMax"))
              for n, e in network[0].items()}
    ref.check(len(bounds) == 4197, "couverture nodale")
    flows = ref.monitor_flows(network[1], doc["bounds_density_kg_m3"])
    day = doc["day"]
    hours, row = ref.inspect_steps(day, 300, bounds, flows, True)
    source = doc["conditions"]["pressure_pa_abs"]["source_11"]
    ref.check(all(abs(p["source_11"] - (source + a["delta_pa"])) <= 1e-7
                  for p, a in zip(hours.values(), program)), "pression imposée différente")
    report = ref.prior.summarize_day(day, program)
    ref.check(all(s["original_high_nodes"] == s["high_nodes"] and
                  isinstance(s["flow_violations_kg_s"], list) for s in day["steps"]),
              "bornes non contrôlées")
    violations = sum(len(s["flow_violations_kg_s"]) for s in day["steps"])
    row.update({k: report[k] for k in (
        "elapsed_s", "observed_steps", "rejected", "last_s", "initial_mass_kg", "stock_change_kg",
        "cumulative_boundary_kg", "maximum_step_balance_kg", "recomputed_max_balance_kg",
        "steps_outside_pressure", "worst_node_margin_pa", "recomputed_over_1e_7")})
    row.update(initial_sha256=start, prefix_sha256=prefix(day), schedule_sha256=day["schedule_sha256"],
               delta_pa=program[-1]["delta_pa"], terminal_pa=hours[86400]["source_11"],
               stationary_checks=stationary["limits_checked"], peak_rss_kib=day["peak_rss_kib"],
               flow_violations=violations)
    row["gates"] = gates(report["study_pass"], row)
    return row


def gates(study_pass, row):
    return dict(limits_and_mass=study_pass and not row["flow_violations"]
                and not row["samples_outside_flow"] and not row["hourly_outside"]
                and not row["recomputed_over_1e_7"],
                inventory_within_1kg=abs(row["stock_change_kg"]) < 1,
                under_300_s=row["elapsed_s"] < 300)


def replay(binary, seeds, code, law, program, path):
    with tempfile.TemporaryDirectory(dir=path.parent) as tmp:
        target = Path(tmp) / path.name
        subprocess.run([binary, "--nomination", f"nomination_hot_{code}.scn",
                        seeds / f"i{code}.json", seeds / f"i{code}-seed.json", target,
                        "-", "jour-strict", program], check=True,
                       env=dict(os.environ, STOCKAGE=law, PAS_MAX="300"))
        os.link(target, path)


def fixed(archive, network, out, code, law):
    path = out / "temoins" / f"j{code}-300-{law}.json"
    doc = json.loads(path.read_bytes())
    ref.configuration(doc, code, law, 300)
    row = audit(archive, network, doc, code, law, original(code))
    ref.check(row["gates"]["limits_and_mass"], "témoin hors limites ou bilan incorrect")
    row["sha256"] = ref.digest(path)
    return row


def campaign(archive, seeds, out, code, law, binary=None):
    """Reprendre les essais déjà présents ou les relire sans jamais appeler le moteur."""
    ref.inputs(archive, seeds, code)
    folder = out / f"{code}-{law}"
    metadata = folder / "lanceur.json"
    provenance = json.loads((out / "temoins/lanceur.json").read_text())
    ref.check(provenance["manifest"] == ref.digest(ref.HERE / "entrees.json"), "manifeste différent")
    network = ref.prior.load(archive)
    witness = fixed(archive, network, out, code, law)
    identity = dict(provenance, witness=witness["sha256"])
    if binary:
        ref.inputs(Path("dat"), seeds, code)
        ref.check(provenance["binary"] == ref.digest(binary) and
                  provenance["rayon"] == os.getenv("RAYON_NUM_THREADS") and
                  provenance["omp"] == os.getenv("OMP_NUM_THREADS"), "moteur ou fils différents")
        folder.mkdir(parents=True, exist_ok=True)
        ref.check(metadata.exists() or not (folder / "1.json").exists(), "essai sans provenance")
        write_once(metadata, identity)
    ref.check(json.loads(metadata.read_text()) == identity, "témoin ou provenance différents")
    previous = original(code)[-1]["delta_pa"], witness["stock_change_kg"]
    result = dict(code=code, law=law, grid_s=300, provenance=provenance,
                  baseline=witness, trials=[], restored=witness["gates"]["inventory_within_1kg"])
    if result["restored"]:
        return result
    delta = initial_guess(code, previous[1])
    for i in range(1, MAX_TRIALS + 1):
        command, path = folder / f"{i}-act.json", folder / f"{i}.json"
        program = actions(code, delta)
        if binary:
            write_once(command, program)
            if not path.exists():
                print(f"{path}  delta_pa={delta}", file=sys.stderr, flush=True)
                replay(binary, seeds, code, law, command, path)
        ref.check(json.loads(command.read_text()) == program, "consigne différente")
        doc = json.loads(path.read_bytes())
        if "report" not in doc.get("day", {}):
            result["trials"].append(dict(status="incomplete", sha256=ref.digest(path),
                                         actions_sha256=ref.digest(command)))
            break
        row = audit(archive, network, doc, code, law, program)
        ref.check(row["prefix_sha256"] == witness["prefix_sha256"],
                  "trajectoire témoin différente avant ou à 23 h")
        row.update(sha256=ref.digest(path), actions_sha256=ref.digest(command))
        result["trials"].append(row)
        if not row["gates"]["limits_and_mass"]:
            break
        if row["gates"]["inventory_within_1kg"]:
            result["restored"] = True
            break
        if i < MAX_TRIALS:
            current = delta, row["stock_change_kg"]
            delta = secant(previous, current)
            previous = current
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("archive", type=Path)
    parser.add_argument("seeds", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--code", choices=ref.CODES, required=True)
    parser.add_argument("--law", choices=ref.LAWS, required=True)
    args = parser.parse_args()
    result = campaign(args.archive, args.seeds, args.out, args.code, args.law, args.binary)
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(0 if result["restored"] else 1)
