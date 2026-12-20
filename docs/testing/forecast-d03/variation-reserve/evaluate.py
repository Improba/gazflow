"""Confrontation hors ligne entre la variation D03 et la persistance à 24 h."""

import argparse
from collections import defaultdict
from datetime import datetime, timedelta
from hashlib import sha256
import json
from math import ceil, isfinite, sin, tau
from pathlib import Path
from random import Random
from statistics import mean
import sys
from zoneinfo import ZoneInfo


HERE = Path(__file__).resolve().parent
HOUR = timedelta(hours=1)
STRONG_CHANGE = {"niveau", "niveau_retour"}


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def verify_hashes(manifest, sources):
    hashes = {}
    for line in manifest.read_text(encoding="utf-8").splitlines():
        expected, name = line.split()
        path = sources[name]
        if digest(path) != expected:
            raise ValueError(f"Empreinte invalide pour {path}")
        hashes[name] = expected
    if set(hashes) != set(sources):
        raise ValueError(f"Liste d'empreintes incomplète dans {manifest}")
    return hashes


def fixture(case, plan, mode, first, observation):
    history_hours = plan["history_days"] * 24
    rng = Random(case["seed"])
    phase = rng.randrange(24)
    rng_delivery = Random(case["seed"] ^ 0x7DF14E1152215853)
    daily_noise = {day: rng.uniform(-0.15, 0.15)
                   for day in range(-plan["history_days"], 7)}
    issues = []
    arrivals = []
    for h in range(-history_hours, plan["scored_hours"]):
        issue = first + h * HOUR
        angle = tau * ((h + phase) % 24) / 24
        value = 8.5 + 1.55 * sin(angle) + 0.42 * sin(2 * angle + 0.3)
        if case["profile"] == "fixe":
            value += 0.3 if issue.weekday() < 5 else -0.3
        if case["profile"] == "variable":
            value += 0.19 * sin(tau * (h // 24) / 7) + daily_noise[h // 24]
            value += rng.uniform(-0.04, 0.04)
        if case["start"] <= h < case["return"]:
            if case["ramp"]:
                elapsed = h - case["start"] + 1
                remaining = case["return"] - h if case["return"] < 168 else elapsed
                value += case["shift"] * min(1.0, elapsed / case["ramp"], remaining / case["ramp"])
            else:
                value += case["shift"]
        delay = 2 if mode == "r12_2h" else rng_delivery.choice((2, 2, 2, 3, 5, 7))
        issues.append(issue)
        arrivals.append(observation(issue, issue + delay * HOUR, value))
    return issues, arrivals


def run_candidate(forecast_fn, arrivals, issues, zone, settings):
    results = list(forecast_fn(arrivals, issues, zone, settings))
    if len(results) != len(issues):
        raise ValueError("Nombre d’émissions du candidat différent du calendrier prescrit")
    for issue, item in zip(issues, results, strict=True):
        if item.issue != issue or item.target != issue:
            raise ValueError(f"Horodatage inattendu à {issue.isoformat()}")
        if item.estimate is not None:
            if not isfinite(item.estimate.value) or item.estimate.value < 0:
                raise ValueError(f"Prévision invalide à {issue.isoformat()}")
            if item.estimate.latest_input > issue:
                raise ValueError(f"Réception future invoquée à {issue.isoformat()}")
        if item.last_calibration_receipt is not None and item.last_calibration_receipt > issue:
            raise ValueError(f"Résidu futur invoqué à {issue.isoformat()}")
        if (item.low is None) != (item.high is None):
            raise ValueError(f"Intervalle incomplet à {issue.isoformat()}")
        if item.low is not None and not 0 <= item.low <= item.high < float("inf"):
            raise ValueError(f"Intervalle invalide à {issue.isoformat()}")
    return results


def row_metrics(rows):
    if not rows:
        return None
    errors = [prediction.estimate.value - actual for prediction, actual in rows]
    intervals = [(prediction, actual) for prediction, actual in rows if prediction.low is not None]
    return {
        "n": len(errors),
        "mae_kg_s": mean(map(abs, errors)),
        "biais_kg_s": mean(errors),
        "max_absolu_kg_s": max(map(abs, errors)),
        "volume_net_kg": sum(errors) * 3600,
        "volume_absolu_kg": sum(map(abs, errors)) * 3600,
        "n_intervalles": len(intervals),
        "couverture": mean(p.low <= y <= p.high for p, y in intervals) if intervals else None,
        "largeur_kg_s": mean(p.high - p.low for p, _ in intervals) if intervals else None,
    }


def scores(rows):
    paired = [row for row in rows
              if row[1].estimate is not None and row[2].estimate is not None]
    return {
        "n_attendus": len(rows),
        "n_communs": len(paired),
        "n_candidat": sum(row[1].estimate is not None for row in rows),
        "n_persistance": sum(row[2].estimate is not None for row in rows),
        "candidat": row_metrics([(row[1], row[3]) for row in paired]),
        "persistance": row_metrics([(row[2], row[3]) for row in paired]),
    }


def scored_case(case, plan, mode, first, base, candidate, zone, settings):
    issues, arrivals = fixture(case, plan, mode, first, base.Observation)
    predicted = run_candidate(candidate.walk_forward, arrivals, issues, zone, settings)
    reference = [period["same_hour"] for period in base.walk_forward(arrivals, issues, zone, settings)]
    cutoffs = {0, 168}
    for transition in (case["start"], case["return"]):
        if transition < 168:
            cutoffs.update((transition + 2, min(transition + 8, 168)))
    verified = []
    for offset in sorted(cutoffs):
        cutoff = first + offset * HOUR
        prefix = [issue for issue in issues if issue < cutoff]
        if not prefix:
            continue
        as_of = [row for row in arrivals if row.received <= prefix[-1]]
        rerun = run_candidate(candidate.walk_forward, as_of, prefix, zone, settings)
        verified.append({"emissions": len(prefix), "receptions": len(as_of),
                         "dernier_instant": prefix[-1].isoformat(),
                         "invariant": rerun == predicted[:len(prefix)]})
    first_selection = first - timedelta(days=plan["selection_days"])
    calibration = sorted(row.value for row in arrivals
                         if first_selection <= row.start < first and row.received <= first)
    threshold = calibration[ceil(plan["peak_quantile"] * len(calibration)) - 1]
    n = plan["scored_hours"]
    weekly = list(zip(range(n), predicted[-n:], reference[-n:],
                      (row.value for row in arrivals[-n:]), strict=True))
    groups = {
        "semaine": weekly,
        "pointes": [row for row in weekly if row[3] >= threshold],
        "premieres_24h_du_changement": [row for row in weekly
            if case["start"] <= row[0] < min(case["return"], case["start"] + 24)],
        "premieres_24h_du_retour": [row for row in weekly if case["return"] <= row[0] < case["return"] + 24],
        "jours": [weekly[h:h + 24] for h in range(0, n, 24)],
    }
    result = {
        "id": case["id"],
        "famille": case["family"],
        "mode": mode,
        "seuil_pointe_kg_s": threshold,
        "n_calibration_pointe": len(calibration),
        "prefixes": verified,
        **{name: scores(rows) for name, rows in groups.items() if name != "jours"},
        "jours": [scores(rows) for rows in groups["jours"]],
    }
    return result, groups


def acceptable(group, metric, margin, plan, gain=0.0, transform=abs):
    if not group["n_attendus"] or group["n_communs"] != group["n_attendus"]:
        return False
    candidate = transform(group["candidat"][metric])
    reference = transform(group["persistance"][metric])
    return candidate <= reference * (1.0 - gain) + margin + plan["numeric_tolerance"]


def judge(plan, cases, first, base, candidate, zone, settings):
    results = []
    checks = []
    for mode in plan["delivery_modes"]:
        pooled = defaultdict(list)
        for case in cases:
            result, groups = scored_case(case, plan, mode, first, base, candidate, zone, settings)
            results.append(result)
            prefix = f"{mode}/{case['id']}"
            checks.extend([
                (f"{prefix}/causalite", all(x["invariant"] for x in result["prefixes"])),
                (f"{prefix}/mae_semaine", acceptable(
                    result["semaine"], "mae_kg_s", plan["weekly_case_margin_kg_s"], plan)),
                (f"{prefix}/volume_net_semaine", acceptable(
                    result["semaine"], "volume_net_kg", plan["weekly_absolute_volume_margin_kg"], plan)),
            ])
            if result["pointes"]["n_attendus"]:
                checks.append((f"{prefix}/mae_pointes", acceptable(
                    result["pointes"], "mae_kg_s", plan["weekly_peak_case_margin_kg_s"], plan)))
            if case["family"] == "temoin":
                for day, group in enumerate(result["jours"], 1):
                    checks.append((f"{prefix}/mae_jour_temoin_{day}", acceptable(
                        group, "mae_kg_s", plan["control_day_margin_kg_s"], plan)))
            if groups["premieres_24h_du_retour"]:
                checks.append((f"{prefix}/mae_apres_retour", acceptable(
                    result["premieres_24h_du_retour"], "mae_kg_s",
                    plan["post_change_day_margin_kg_s"], plan)))
            if case["family"] in STRONG_CHANGE:
                for name in ("semaine", "pointes", "premieres_24h_du_changement"):
                    pooled[name].extend(groups[name])
        for name, rows in pooled.items():
            group = scores(rows)
            checks.append((f"{mode}/changements_de_niveau/{name}", acceptable(
                group, "mae_kg_s", 0.0, plan, plan["strong_change_relative_gain"])))
        results.append({"mode": mode, "changements_de_niveau_groupes":
                        {name: scores(rows) for name, rows in pooled.items()}})
    return {
        "cas": results,
        "criteres": dict(checks),
        "echecs": [label for label, passed in checks if not passed],
        "admis": all(passed for _, passed in checks),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", required=True, type=Path, help="Fichier variation.py gelé")
    parser.add_argument("--baseline", required=True, type=Path, help="Fichier forecast.py gelé")
    parser.add_argument("--output", required=True, type=Path, help="Nouveau rapport JSON")
    args = parser.parse_args()
    protocol_files = {name: HERE / name for name in
                      ("evaluate.py", "protocole.md", "plan.json", "reserve.json", "sources.sha256")}
    protocol = verify_hashes(HERE / "gel.sha256", protocol_files)
    sources = {"variation.py": args.candidate.resolve(), "forecast.py": args.baseline.resolve()}
    frozen_sources = verify_hashes(HERE / "sources.sha256", sources)
    plan = json.loads((HERE / "plan.json").read_text(encoding="utf-8"))
    cases = json.loads((HERE / "reserve.json").read_text(encoding="utf-8"))
    sys.dont_write_bytecode = True
    sys.path[0:0] = list(dict.fromkeys(str(path.parent) for path in sources.values()))
    import forecast as base
    import variation as candidate

    if Path(base.__file__).resolve() != sources["forecast.py"] or Path(candidate.__file__).resolve() != sources["variation.py"]:
        raise ValueError("Les modules chargés ne correspondent pas aux sources gelées")
    settings = base.Settings(**plan["candidate_settings"])
    first = datetime.fromisoformat(plan["begin"])
    zone = ZoneInfo(plan["zone"])
    with args.output.open("x", encoding="utf-8") as out:
        report = judge(plan, cases, first, base, candidate, zone, settings)
        verify_hashes(HERE / "gel.sha256", protocol_files)
        verify_hashes(HERE / "sources.sha256", sources)
        report.update(schema=plan["schema"], protocole_sha256=protocol,
                      sources_sha256=frozen_sources, debut_utc=first.isoformat())
        json.dump(report, out, ensure_ascii=False, indent=2, allow_nan=False)
        out.write("\n")


if __name__ == "__main__":
    main()
