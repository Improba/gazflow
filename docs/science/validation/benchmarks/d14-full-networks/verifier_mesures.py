"""Recalcule les chiffres publiés à partir des relevés réduits du 20 décembre."""

import json
from math import ceil, isfinite
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
VALIDATION = HERE.parent.parent


def require(condition, message):
    if not condition:
        raise ValueError(message)


def number(value, decimals=3):
    return f"{value:.{decimals}f}".replace(".", ",")


def require_duration(value):
    require(type(value) in (float, int) and isfinite(value) and value > 0,
            f"Durée invalide ({value!r})")


def read_rows(proof, columns):
    require(proof["rows_columns"] == list(columns), "Colonnes du relevé inattendues")
    return [dict(zip(columns, row, strict=True)) for row in proof["rows"]]


def paired_rows(rows, arms, first):
    order = [(pair, arm) for pair in range(21)
             for arm in (first if pair % 2 == 0 else first[::-1])]
    require([(r["pair"], r["arm"]) for r in rows] == order
            and set(arms) == set(first), "Chauffe ou ordre des 20 paires incorrect")
    return {arm: [r for r in rows if r["pair"] and r["arm"] == arm] for arm in arms}


def stats(rows, field, scale=1):
    values = sorted(r[field] / scale for r in rows)
    return median(values), values[ceil(.95 * len(values)) - 1], values[-1]


def verify_d14(proof, readme, assembly_calls=6672, *, binary_id=False):
    phases = ("assembly", "history", "newton_total", "preparation", "results")
    counters = ("accepted_steps", "rejected_steps", "implicit_stages", "factorizations")
    columns = ("pair", "arm", "simulate_ms", "elapsed_s", "cpu_s", "rss_kib",
               *(f"{name}_ns" for name in phases), *counters)
    rows = read_rows(proof, columns)
    for row in rows:
        require(tuple(row[key] for key in counters) == (288, 0, 1728, 2),
                "Compteurs D14 divergents")
        for field in columns[2:-len(counters)]:
            require_duration(row[field])
        require(row["simulate_ms"] < row["elapsed_s"] * 1000, "Temps D14 incohérents")
    require((proof["shared_cpu_quota"], proof["rayon_threads"], proof["max_step_s"],
             proof["simulated_s"], proof["cells"]) == (2, 2, 300, 86400, 3533),
            "Configuration D14 inattendue")
    require(proof["phase_calls"] == {
        "assembly": assembly_calls, "factorization": 2, "history": 1728, "linear_solve": 3456,
        "newton_total": 1728, "preparation": 1728, "results": 1728, "state": 1728,
        "symbolic": 2,
    }, "Compteurs d'appels D14 divergents")
    require(len(set(proof["build_sha256"].values())) == 2, "Binaires D14 indistincts")

    pairs = paired_rows(rows, ("base", "candidate"), ("base", "candidate"))
    arms = tuple(pairs.values())
    fields = [
        ("Médiane de simulation en s", "simulate_ms", 1000, 0),
        ("95e centile de simulation en s", "simulate_ms", 1000, 1),
        ("Maximum de simulation en s", "simulate_ms", 1000, 2),
        ("Médiane du processus en s", "elapsed_s", 1, 0),
        ("Temps CPU médian en s", "cpu_s", 1, 0),
        ("Pic résident médian en Kio", "rss_kib", 1, 0),
        ("Assemblage médian en s", "assembly_ns", 1e9, 0),
        ("Historique médian en s", "history_ns", 1e9, 0),
        ("Newton médian en s", "newton_total_ns", 1e9, 0),
        ("Préparation médiane en s", "preparation_ns", 1e9, 0),
        ("Résultats médians en s", "results_ns", 1e9, 0),
    ]
    for label, field, scale, index in fields:
        decimals = 0 if field == "rss_kib" else 3
        expected = [number(stats(arm, field, scale)[index], decimals) for arm in arms]
        require(f"| {label} | {' | '.join(expected)} |" in readme, f"Ligne D14 divergente ({label})")
    base, candidate = [stats(arm, "simulate_ms")[0] for arm in arms]
    wins = sum(after["simulate_ms"] < before["simulate_ms"]
               for before, after in zip(*arms, strict=True))
    below = [sum(row["simulate_ms"] < 2000 for row in arm) for arm in arms]
    peak_delta = stats(arms[1], "rss_kib")[0] - stats(arms[0], "rss_kib")[0]
    if binary_id:
        changes = [100 * (y["simulate_ms"] / x["simulate_ms"] - 1)
                   for x, y in zip(*arms, strict=True)]
        require(proof["faster_candidate_pairs"] == wins
                and abs(proof["median_paired_change_pct"] - median(changes)) < 1e-10
                and number(median(changes), 2).replace("-", "−") + " %" in readme,
                "Écarts appariés D14 divergents")
    identifier = proof["build_sha256"]["candidate"] if binary_id else proof["candidate_revision"]
    for fragment in (f"{wins}/20 paires", f"{number(100 * (1 - candidate / base), 1)} %",
                     f"{number(base / candidate)} fois", f"{number(peak_delta, 0)} Kio",
                     f"{below[0]}/20 et {below[1]}/20",
                     proof["base_revision"][:7], identifier[:7]):
        require(fragment in readme, f"Synthèse D14 divergente ({fragment})")


def verify_hourly(proof, readme):
    rows = read_rows(proof, ("pair", "arm", "simulate_ms", "elapsed_s", "balance_kg"))
    for row in rows:
        require_duration(row["simulate_ms"])
        require_duration(row["elapsed_s"])
        require(row["simulate_ms"] < row["elapsed_s"] * 1000 and abs(row["balance_kg"]) <= .001,
                "Temps ou bilan horaire incohérent")
    expected = (2, 1, 86400, 24, [150, 75], ["pressure_pa_abs", "mass_flow_kg_s", "linepack_kg"])
    fields = ("shared_cpu_quota", "rayon_threads", "simulated_s", "comparison_times",
              "reference_steps_s", "maxima_columns")
    require(tuple(proof[key] for key in fields) == expected, "Configuration horaire inattendue")
    controls = proof["controls"]
    for arm in ("coarse", "fine"):
        require(controls["300"]["runs"][arm]["samples_sha256"]
                == controls["3600"]["runs"][arm]["samples_sha256"], "Références horaires divergentes")
    labels = {"default": "Doublement", "embedded": "Embarqué"}
    limits = (100, .01, 10)
    for ceiling in (300, 3600):
        control = controls[str(ceiling)]
        require(all(0 <= value <= limit / 4 for value, limit in
                    zip(control["reference_refinement_maxima"], limits, strict=True)),
                "Raffinement temporel insuffisant")
        for index, (arm, label) in enumerate(labels.items()):
            run = control["runs"][arm]
            count = 86400 // ceiling
            expected_stages = (1728, 580) if ceiling == 300 else (144, 52)
            require((run["accepted_steps"], run["rejected_steps"], run["implicit_stages"])
                    == (count, 0, expected_stages[index]), "Compteurs horaires divergents")
            require_duration(run["duration_ms"])
            require(0 <= run["absolute_balance_kg"] <= .001, "Bilan horaire invalide")
            maxima = control["maxima_against_fine"][arm]
            require(all(0 <= value <= limit for value, limit in zip(maxima, limits, strict=True)),
                    "Écart à la référence horaire trop grand")
            values = [number(value, decimals) for value, decimals in zip(maxima, (6, 10, 7), strict=True)]
            line = (f"| {ceiling} | {label} | {count} | {expected_stages[index]} | "
                    f"{number(run['duration_ms'] / 1000)} | {' | '.join(values)} |")
            require(line in readme, f"Contrôle horaire non conforme au tableau ({ceiling}, {label})")

    pairs = paired_rows(rows, tuple(labels), ("embedded", "default"))
    for arm, label in labels.items():
        for field, measured, scale in (("simulate_ms", "simulation", 1000),
                                       ("elapsed_s", "processus complet", 1)):
            values = [number(value) for value in stats(pairs[arm], field, scale)]
            below = sum(row[field] / scale < 2 for row in pairs[arm])
            line = f"| {label} | {measured} | {' | '.join(values)} | {below}/20 |"
            require(line in readme, f"Répétitions horaires divergentes ({label}, {measured})")


def verify_582(proof, readme):
    columns = ("step_s", "mesh_m", "cells", "simulate_ms", "accepted_steps", "rejected_steps",
               "implicit_stages", "max_mass_residual_kg", "branches_checked", "terminals_checked",
               "nodes_outside_bounds", "branch_limits_ok", "terminal_limits_ok")
    rows = read_rows(proof, columns)
    require((proof["mode"], proof["rayon_threads"], proof["simulated_s"]) == ("directed", 2, 43200),
            "Configuration du témoin 582 inattendue")
    expected = [(300, 2000), (150, 2000), (75, 2000), (150, 1000), (300, 2000), (300, 2000)]
    require([(r["step_s"], r["mesh_m"]) for r in rows] == expected, "Passages 582 manquants")
    for row in rows:
        require_duration(row["simulate_ms"])
        count = 43200 // row["step_s"]
        require((row["accepted_steps"], row["rejected_steps"], row["implicit_stages"]) == (count, 0, 2 * count)
                and row["cells"] == (896 if row["mesh_m"] == 2000 else 1605),
                "Compteurs du témoin 582 divergents")
        require((row["branches_checked"], row["terminals_checked"], row["nodes_outside_bounds"])
                == (609, 160, 0) and row["branch_limits_ok"] is True and row["terminal_limits_ok"] is True
                and 0 <= row["max_mass_residual_kg"] <= .001, "Contrôles du témoin 582 non satisfaits")
    durations = [row["simulate_ms"] / 1000 for row in rows if row["step_s"] == 300]
    require(median(durations) < 5, "Budget exploratoire du témoin 582 dépassé")
    values = [number(value) for value in (*durations, median(durations))]
    require(f"| 300 s, 2 km | {' | '.join(values)} |" in readme, "Chronos 582 divergents")

    labels = {"300_150": "300 et 150 s", "150_75": "150 et 75 s", "300_75": "300 et 75 s",
              "2000_1000": "2 km et 1 km à 150 s"}
    require(set(proof["refinements"]) == labels.keys(), "Raffinements 582 manquants")
    for key, label in labels.items():
        pressure, flow, stock, energy = proof["refinements"][key]
        require(0 <= pressure <= 1000 and 0 <= flow <= .25 and 0 <= stock <= 100 and 0 <= energy <= .005,
                "Écart de raffinement 582 trop grand")
        cells = [number(pressure), number(flow, 6), number(stock),
                 number(100 * energy, 9 if key == "2000_1000" else 6)]
        require(f"| {label} | {' | '.join(cells)} |" in readme, f"Raffinement 582 divergent ({label})")


def main():
    proof = json.loads((HERE / "mesures-fe2a512.json").read_text(encoding="utf-8"))
    verify_d14(proof["d14"], (HERE / "README.md").read_text(encoding="utf-8"))
    latest = json.loads((HERE / "mesures-600bb6e.json").read_text(encoding="utf-8"))
    verify_d14(latest, (HERE / "optimisation-600bb6e.md").read_text(encoding="utf-8"))
    refined = json.loads((HERE / "parallele.json").read_text(encoding="utf-8"))
    reuse = json.loads((HERE / "reemploi.json").read_text(encoding="utf-8"))
    verify_d14(reuse, (HERE / "reemploi.md").read_text(encoding="utf-8"), assembly_calls=6673)
    require(reuse["base_revision"] == "b0644056b49adb60d1c4651de82a4724cd6549a1"
            and reuse["build_sha256"]["base"] == refined["binary_sha256"]
            and all(reuse[k] == refined[k] for k in ("samples_sha256", "terminal_state_sha256")),
            "Origine ou trajectoires du banc de réemploi modifiées")
    compact = json.loads((HERE / "residus-compacts-mesures.json").read_text(encoding="utf-8"))
    verify_d14(compact, (HERE / "residus-compacts-mesures.md").read_text(encoding="utf-8"),
               assembly_calls=6673, binary_id=True)
    require(compact["base_revision"] == "ff836784b240682028f76383aacd19c89479cad5"
            and compact["forced_bypass_stations"] == 29
            and all(compact[k] == reuse[k] for k in ("samples_sha256", "terminal_state_sha256")),
            "Origine ou trajectoires du banc de résidus modifiées")
    previous = proof["d14"]
    require(latest["base_revision"] == previous["candidate_revision"]
            and latest["build_sha256"]["base"] == previous["build_sha256"]["candidate"]
            and latest["candidate_revision"] == "600bb6efa3e1930fdbbef7dfb57f5e74a0b3cd85",
            "Révisions ou binaire de référence D14 divergents")
    for key in ("samples_sha256", "terminal_state_sha256"):
        require(latest[key] == previous[key], f"Empreinte de trajectoire D14 différente ({key})")
    verify_hourly(proof["hourly"], (VALIDATION / "transient/b13/README.md").read_text(encoding="utf-8"))
    verify_582(proof["witness_582"], (HERE.parent / "temoin-582/README.md").read_text(encoding="utf-8"))
    print("Mesures publiées vérifiées pour D14, B13 et le témoin 582.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, KeyError, TypeError, ValueError) as error:
        raise SystemExit(f"Contrôle des mesures en échec. {error}") from None
