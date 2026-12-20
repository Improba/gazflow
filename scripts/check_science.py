"""Contrôle hors ligne des renvois et des tableaux scientifiques versionnés."""

import argparse
import json
import re
import subprocess
import sys
from difflib import unified_diff
from functools import lru_cache
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
SCIENCE = ROOT / "docs/science"
VALIDATION = SCIENCE / "validation"
HYDROGEN = VALIDATION / "transhyde"
NITROGEN = VALIDATION / "transient/e06/detente"
TRIANGLE = VALIDATION / "transient/osiadacz_triangle"


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def number(value, digits, sign=False):
    return (
        format(value, ("+" if sign else "") + f".{digits}f")
        .replace(".", ",")
        .replace("-", "−")
    )


def pressure_table():
    report = read(HYDROGEN / "comparaison-pression.json")
    omitted = sum(report["omitted"].values())
    if (
        report["all"]["gazflow"]["n"] + omitted + len(report["failed"])
        != report["total"]
    ):
        raise ValueError("Nombre de conduites incohérent dans le bilan de pression")
    lines = [
        "| Calcul | Conduites | Médiane (Pa) | 95e centile (Pa) | Maximum (Pa) |",
        "|---|---:|---:|---:|---:|",
    ]
    for subset, label in [
        ("all", "Toutes les conduites retenues"),
        ("changed", "Variation du débit ≥ 10 %"),
    ]:
        for model, title in [("gazflow", "GazFlow"), ("same_drop", "Chute conservée")]:
            row = report[subset][model]
            errors = (row["median_pa"], row["p95_pa"], row["worst"][1])
            lines.append(
                f"| {label}, {title} | {row['n']} | "
                + " | ".join(number(v, 3) for v in errors)
                + " |"
            )
    status = (
        "Toutes les résolutions retenues aboutissent."
        if not report["failed"]
        else f"{len(report['failed'])} résolutions échouent."
    )
    lines.append(
        f"\nSur {report['total']} conduites, {omitted} sont écartées avant résolution. {status} Le débit change de sens sur {report['all']['reversed_flow']} conduites."
    )
    return "\n".join(lines)


def stock_table():
    lines = [
        "| Loi et cas de référence | Cas évalué | Conduites | Maximum relatif (%) | Maximum absolu (Nm³) |",
        "|---|---:|---:|---:|---:|",
    ]
    for file, label, cases in [
        ("ports", "GERG-2008, cas 3", [2, 5]),
        ("papay", "Papay, cas 1", [4]),
    ]:
        rows = read(HYDROGEN / f"comparaison-{file}.json")
        if sorted((r["case"], r["law"]) for r in rows) != [
            (c, m) for c in cases for m in ("ports", "uniform")
        ]:
            raise ValueError(f"Séries de stock absentes ou redondantes dans {file}")
        for row in rows:
            if row["law"] == "ports":
                rel = abs(row["worst"][0]["error_pct"])
                absolute = abs(row["max_nm3"]["delta_nm3"])
                lines.append(
                    f"| {label} | {row['case']} | {row['n']} | {number(rel, 8)} | {number(absolute, 4)} |"
                )
    return "\n".join(lines)


def nitrogen_table():
    reports = read(NITROGEN / "gaz_reel.json")["results"]
    models = {r["law"]: r["rows"] for r in reports if r["initial_pa"] == 5130000}
    samples = read(NITROGEN / "confrontation.json")["cases"]
    lines = [
        "| Baisse depuis le repos (bar) | Délai mesuré (µs) | Écart gaz parfait (µs) | Écart Peng-Robinson (µs) | Écart HEOS (µs) |",
        "|---:|---:|---:|---:|---:|",
    ]
    for obs, *variants in zip(
        samples, models["ideal"], models["PR"], models["HEOS"], strict=True
    ):
        drop = obs["drop_bar"]
        delay = obs["observed"]["delay_us"]
        if any(
            v["drop_bar"] != drop or abs(v["delay_us"] - delay - v["error_us"]) > 1e-6
            for v in variants
        ):
            raise ValueError(f"Seuil ou délai d’azote incohérent à {drop} bar")
        errors = " | ".join(number(v["error_us"], 1, True) for v in variants)
        lines.append(f"| {drop} | {number(delay, 1)} | {errors} |")
    return "\n".join(lines)


def triangle_table():
    data = read(TRIANGLE / "comparison.json")
    (run,) = (r for r in data["runs"] if r["run"] == ["colebrook", 1, 180])
    lines = [
        "| Mesure | Erreur absolue moyenne | Maximum | Biais | Dans la précision de lecture |",
        "|---|---:|---:|---:|---:|",
    ]
    for field, title in [
        ("p2_bar_abs", "Pression 2 en bar"),
        ("p3_bar_abs", "Pression 3 en bar"),
        ("entry_1_sm3_s", "Entrée en Sm³/s"),
        *((f"pipe_{i}_sm3_s", f"Conduite {i} en Sm³/s") for i in range(1, 4)),
        ("linepack_msm3", "Stock en millions de Sm³"),
    ]:
        row = run["deviations"][field]
        lines.append(
            f"| {title} | {number(row['mean_abs'], 5)} | {number(row['maximum'], 5)} | {number(row['bias'], 5, True)} | {row['within_reading']}/49 |"
        )
    return "\n".join(lines)


def update_block(text, key, table):
    start, stop = f"<!-- chiffres:{key} -->", f"<!-- fin:{key} -->"
    if (
        text.count(start) != 1
        or text.count(stop) != 1
        or text.index(start) > text.index(stop)
    ):
        raise ValueError(f"Délimiteurs absents ou ambigus pour {key}")
    return (
        text[: text.index(start) + len(start)]
        + "\n"
        + table
        + "\n"
        + text[text.index(stop) :]
    )


def check_tables(write):
    for path, blocks in [
        (
            HYDROGEN / "README.md",
            [("pression", pressure_table), ("stock", stock_table)],
        ),
        (NITROGEN / "gaz_reel.md", [("azote", nitrogen_table)]),
        (TRIANGLE / "simone.md", [("triangle", triangle_table)]),
    ]:
        old = path.read_text(encoding="utf-8")
        new = old
        for key, renderer in blocks:
            new = update_block(new, key, renderer())
        if old != new:
            if not write:
                diff = "".join(
                    unified_diff(old.splitlines(True), new.splitlines(True), n=1)
                )
                raise ValueError(
                    f"Tableau différent du rapport dans {path.relative_to(ROOT)}\n{diff}"
                )
            path.write_text(new, encoding="utf-8")


@lru_cache(maxsize=None)
def anchors(path):
    text = path.read_text(encoding="utf-8")
    headings = re.findall(r"^#{1,6}[ \t]+(.+)$", text, re.MULTILINE)
    ids = set(re.findall(r'<(?:a|span)\s+(?:name|id)="([^"]+)"', text))
    for title in headings:
        slug = re.sub(r"[^\w -]", "", title.strip().lower()).replace(" ", "-")
        target = slug
        i = 0
        while target in ids:
            i += 1
            target = f"{slug}-{i}"
        ids.add(target)
    return ids


def check_links(root, paths):
    errors = []
    count = 0
    for path in paths:
        fence = None
        for line_num, line in enumerate(
            path.read_text(encoding="utf-8").splitlines(), 1
        ):
            if line.lstrip().startswith(("```", "~~~")):
                marker = line.lstrip()[:3]
                if not fence or fence == marker:
                    fence = marker if not fence else None
                continue
            if fence:
                continue
            for raw in re.findall(r"\]\(([^\s)]+)\)", line):
                url = urlsplit(raw)
                if url.scheme or url.netloc:
                    continue
                target = (
                    (path.parent / unquote(url.path)).resolve() if url.path else path
                )
                count += 1
                if (
                    not target.is_relative_to(root)
                    or not target.exists()
                    or (
                        url.fragment
                        and target.suffix == ".md"
                        and unquote(url.fragment) not in anchors(target)
                    )
                ):
                    errors.append(f"{path.relative_to(root)}:{line_num} → {raw}")
    if errors:
        raise ValueError("Liens locaux non résolus\n" + "\n".join(errors))
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--write-tables",
        action="store_true",
        help="Actualiser les quatre tableaux depuis les rapports déjà vérifiés.",
    )
    args = parser.parse_args()
    check_tables(args.write_tables)
    files = [
        ROOT / "README.md",
        ROOT / "docs/testing/README.md",
        *sorted(SCIENCE.rglob("*.md")),
        ROOT / "docs/plans/plan-implementation-simone.md",
    ]
    count = check_links(ROOT, files)
    print(
        f"{count} liens locaux vérifiés dans {len(files)} documents, quatre tableaux conformes."
    )
    subprocess.run(
        [
            sys.executable,
            "-B",
            str(VALIDATION / "benchmarks/d14-full-networks/verifier_mesures.py"),
        ],
        check=True,
    )


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, TypeError, KeyError, IndexError) as exc:
        sys.exit(f"Contrôle de la documentation scientifique en échec. {exc}")
