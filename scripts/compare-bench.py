#!/usr/bin/env python3
"""Compare les médianes Criterion de la révision candidate à celles de la base.

Chaque répertoire est soit un répertoire Criterion unique (``**/new/estimates.json``),
soit un répertoire de tours ``tour-1``, ``tour-2``… produit par
``scripts/bench-ci.sh ab``. Les tours de même nom sont appariés : pour chaque banc,
le rapport d'un tour vaut candidat/base et la décision porte sur la médiane de ces
rapports. Un banc régresse seulement si les trois conditions tiennent :

* la médiane des rapports dépasse ``--seuil`` (1,25 par défaut) ;
* au moins la fraction ``--constance`` des tours (3/4 par défaut, arrondie au
  supérieur) dépasse ``--seuil-tour`` (1,10 par défaut) ; une majorité simple
  serait déjà impliquée par la médiane, d'où cette majorité qualifiée ;
* la médiane des écarts absolus dépasse ``--plancher-ns`` (10 ns par défaut),
  pour que les bancs de quelques nanosecondes, sensibles à la fréquence du
  processeur, ne décident pas seuls.

Une garde globale échoue aussi si la moyenne géométrique des rapports médians de
tous les bancs appariés dépasse ``--seuil-global`` (1,10 par défaut). Un banc
mesuré d'un seul côté (ajouté, renommé ou retiré) et une base absente ou vide
donnent un avertissement, pas un échec. Avec ``--non-bloquant``, le rapport est
le même mais le code de sortie reste 0. Si ``GITHUB_STEP_SUMMARY`` est défini,
un tableau Markdown y est ajouté.
"""
import argparse
import json
import math
import os
import re
import statistics
from dataclasses import dataclass, field
from pathlib import Path

TOUR = re.compile(r"^tour-(\d+)$")


def medians(directory):
    """Lit les médianes (ns) d'un répertoire Criterion unique, indexées par banc."""
    measurements = {}
    for path in directory.glob("**/new/estimates.json"):
        name = path.parent.parent.relative_to(directory).as_posix()
        median = json.loads(path.read_text())["median"]["point_estimate"]
        if not math.isfinite(median) or median <= 0:
            raise ValueError(f"{name}: invalid median {median}")
        measurements[name] = median
    if not measurements:
        raise ValueError(f"{directory}: no Criterion estimates")
    return measurements


def rounds(directory):
    """Lit les tours d'un répertoire : ``{nom du tour: {banc: médiane en ns}}``.

    Un répertoire sans sous-dossier ``tour-N`` est lu comme un tour unique.
    """
    tours = sorted(
        (int(match.group(1)), path)
        for path in directory.iterdir()
        if path.is_dir() and (match := TOUR.match(path.name))
    )
    if not tours:
        return {"tour-1": medians(directory)}
    return {path.name: medians(path) for _, path in tours}


@dataclass(frozen=True)
class Rule:
    """Seuils de la règle de décision (rapports candidat/base, écart en ns)."""

    threshold: float = 1.25
    round_threshold: float = 1.10
    constancy: float = 0.75
    floor_ns: float = 10.0
    global_threshold: float = 1.10


@dataclass
class Bench:
    """Comparaison d'un banc sur les tours appariés."""

    name: str
    base_ns: float
    candidate_ns: float
    ratios: list
    ratio: float
    delta_ns: float
    above: int
    required: int
    regressed: bool


@dataclass
class Report:
    """Résultat complet d'une comparaison."""

    benches: list = field(default_factory=list)
    initial: dict = field(default_factory=dict)
    warnings: list = field(default_factory=list)
    geometric_mean: float | None = None
    global_regressed: bool = False

    @property
    def failed(self):
        """Vrai si un banc ou la garde globale régresse."""
        return self.global_regressed or any(bench.regressed for bench in self.benches)


def initial(candidate):
    """Médiane entre tours de chaque banc candidat, sans base."""
    names = set().union(*candidate.values())
    return {
        name: statistics.median(t[name] for t in candidate.values() if name in t)
        for name in sorted(names)
    }


def compare(candidate, baseline, rule=Rule()):
    """Applique la règle à des tours ``{tour: {banc: ns}}`` ; ``baseline`` peut être ``None``."""
    report = Report()
    if not baseline:
        report.warnings.append("base absente : premières mesures enregistrées, aucune comparaison")
        report.initial = initial(candidate)
        return report
    paired = sorted(candidate.keys() & baseline.keys())
    for tour in sorted(candidate.keys() ^ baseline.keys()):
        report.warnings.append(f"{tour} mesuré d'un seul côté : ignoré")
    if not paired:
        report.warnings.append("aucun tour commun entre base et candidat : aucune comparaison")
        report.initial = initial(candidate)
        return report
    names = set()
    for tour in paired:
        names |= candidate[tour].keys() | baseline[tour].keys()
    for name in sorted(names):
        pairs = [
            (baseline[t][name], candidate[t][name])
            for t in paired
            if name in baseline[t] and name in candidate[t]
        ]
        if not pairs:
            side = "candidat" if any(name in candidate[t] for t in paired) else "base"
            report.warnings.append(f"{name} mesuré seulement côté {side} (ajouté, renommé ou retiré)")
            continue
        ratios = [c / b for b, c in pairs]
        ratio = statistics.median(ratios)
        delta = statistics.median(c - b for b, c in pairs)
        above = sum(r > rule.round_threshold for r in ratios)
        required = math.ceil(rule.constancy * len(ratios))
        report.benches.append(
            Bench(
                name=name,
                base_ns=statistics.median(b for b, _ in pairs),
                candidate_ns=statistics.median(c for _, c in pairs),
                ratios=ratios,
                ratio=ratio,
                delta_ns=delta,
                above=above,
                required=required,
                regressed=ratio > rule.threshold and above >= required and delta > rule.floor_ns,
            )
        )
    if report.benches:
        report.geometric_mean = math.exp(
            statistics.fmean(math.log(bench.ratio) for bench in report.benches)
        )
        report.global_regressed = report.geometric_mean > rule.global_threshold
    return report


def duration(value):
    """Durée lisible à partir de nanosecondes."""
    if value >= 1e6:
        return f"{value / 1e6:.2f} ms"
    if value >= 1e3:
        return f"{value / 1e3:.2f} µs"
    return f"{value:.0f} ns"


def print_report(report, rule):
    """Journal texte, une ligne par banc."""
    for warning in report.warnings:
        print(f"avertissement : {warning}")
    for name, value in report.initial.items():
        print(f"{name}: initial median {value:.0f} ns")
    for bench in report.benches:
        flag = "  RÉGRESSION" if bench.regressed else ""
        print(
            f"{bench.name}: {bench.base_ns:.0f} ns -> {bench.candidate_ns:.0f} ns "
            f"({bench.ratio - 1:+.1%}, {bench.above}/{len(bench.ratios)} tours au-delà de "
            f"{rule.round_threshold - 1:+.0%}){flag}"
        )
    if report.geometric_mean is not None:
        print(
            f"moyenne géométrique des rapports médians : {report.geometric_mean - 1:+.1%} "
            f"(limite {rule.global_threshold - 1:+.0%})"
        )


def summary(report, rule, blocking):
    """Tableau Markdown pour ``GITHUB_STEP_SUMMARY``."""
    policy = "bloquant" if blocking else "non bloquant, rapport seul"
    lines = [
        "## Banc Criterion",
        "",
        f"Règle ({policy}) : un banc régresse si la médiane des rapports dépasse "
        f"{rule.threshold - 1:+.0%}, si au moins {rule.constancy:.0%} des tours dépassent "
        f"{rule.round_threshold - 1:+.0%} et si l'écart médian dépasse {rule.floor_ns:g} ns. "
        f"Garde globale : moyenne géométrique au-delà de {rule.global_threshold - 1:+.0%}.",
        "",
    ]
    lines += [f"- Avertissement : {warning}" for warning in report.warnings]
    if report.warnings:
        lines.append("")
    if report.initial:
        lines += ["| Banc | Médiane initiale |", "|---|---:|"]
        lines += [f"| `{name}` | {duration(value)} |" for name, value in report.initial.items()]
        return "\n".join(lines) + "\n"
    if report.geometric_mean is not None:
        verdict = "échec" if report.global_regressed else "ok"
        regressed = sum(bench.regressed for bench in report.benches)
        lines += [
            f"**Moyenne géométrique : {report.geometric_mean - 1:+.1%}** ({verdict}). "
            f"Bancs en régression : {regressed} sur {len(report.benches)}.",
            "",
        ]
    lines += [
        "| Banc | Base | Candidat | Rapport médian | Tours au-delà | Rapports par tour | Verdict |",
        "|---|---:|---:|---:|---:|---|---|",
    ]
    for bench in sorted(report.benches, key=lambda b: (not b.regressed, -b.ratio)):
        per_round = " ".join(f"{r:.2f}" for r in bench.ratios)
        verdict = "**régression**" if bench.regressed else "ok"
        lines.append(
            f"| `{bench.name}` | {duration(bench.base_ns)} | {duration(bench.candidate_ns)} "
            f"| {bench.ratio - 1:+.1%} | {bench.above}/{len(bench.ratios)} | {per_round} | {verdict} |"
        )
    return "\n".join(lines) + "\n"


def main(argv=None):
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("candidate", type=Path, help="mesures de la révision candidate")
    parser.add_argument("--base", type=Path, help="mesures de la révision de base (facultatif)")
    parser.add_argument("--seuil", type=float, default=Rule.threshold,
                        help="rapport médian maximal (défaut : 1.25)")
    parser.add_argument("--seuil-tour", type=float, default=Rule.round_threshold,
                        help="rapport d'un tour compté comme hausse (défaut : 1.10)")
    parser.add_argument("--constance", type=float, default=Rule.constancy,
                        help="fraction minimale de tours en hausse (défaut : 0.75)")
    parser.add_argument("--plancher-ns", type=float, default=Rule.floor_ns,
                        help="écart absolu médian minimal en ns (défaut : 10)")
    parser.add_argument("--seuil-global", type=float, default=Rule.global_threshold,
                        help="moyenne géométrique maximale des rapports médians (défaut : 1.10)")
    parser.add_argument("--non-bloquant", action="store_true",
                        help="rapporter une régression sans échouer")
    args = parser.parse_args(argv)
    rule = Rule(args.seuil, args.seuil_tour, args.constance, args.plancher_ns, args.seuil_global)
    candidate = rounds(args.candidate)
    baseline = None
    if args.base is not None and args.base.is_dir() and any(args.base.iterdir()):
        baseline = rounds(args.base)
    report = compare(candidate, baseline, rule)
    print_report(report, rule)
    if path := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(path, "a", encoding="utf-8") as stream:
            stream.write(summary(report, rule, not args.non_bloquant))
    if report.failed and args.non_bloquant:
        print("::warning::régression de performance détectée (non bloquant pour cet événement)")
        return 0
    return int(report.failed)


if __name__ == "__main__":
    raise SystemExit(main())
