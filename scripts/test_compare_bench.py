#!/usr/bin/env python3
"""Tests de la règle de décision du banc Criterion (scripts/compare-bench.py).

Les mesures sont synthétiques : des fichiers ``estimates.json`` minimaux écrits
dans un répertoire temporaire, avec un bruit multiplicatif tiré d'un générateur
à graine fixe. Lancement : ``python3 -B scripts/test_compare_bench.py``.
"""
import contextlib
import importlib.util
import io
import json
import math
import os
import random
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SPEC = importlib.util.spec_from_file_location(
    "compare_bench", Path(__file__).with_name("compare-bench.py")
)
compare_bench = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(compare_bench)

# Ordres de grandeur des 54 bancs suivis (campagne n° 152) : de 18 ns à 54 ms.
SCALES = {
    **{f"GasLib-{n}/{r}_{s}": t
       for n, t in [("135", 1.3e6), ("582", 2.4e6), ("4197", 2.2e7)]
       for r in ["gerg_direct", "gerg_pressure_table"] for s in ["cold", "warm"]},
    "gerg_direct/1_component": 1.1e3,
    "gerg_direct/5_components": 3.3e3,
    "gerg_direct/21_components": 8.7e3,
    **{f"{table}/{kind}": t
       for table, t in [("gerg_pressure_table", 20.0), ("gerg_thermal_table", 32.0),
                        ("gerg_local_ternary_table", 45.0), ("gerg_simplex_table", 350.0),
                        ("gerg_thermal_binary_table", 270.0), ("gerg_thermal_ternary_table", 560.0)]
       for kind in ["compressibility", "compressibility_with_derivatives", "state_and_derivatives"]},
    **{f"gerg_local_{name}/cache_hit": 25.0 for name in ["binary_gas_h_hydrogen", "ternary_table"]},
    **{f"sparse_saddle/{step}/{n}": t
       for step, t in [("analyze", 8e5), ("factorize", 4e5), ("solve", 4e4)]
       for n in ["10000", "100000"]},
}


def write(directory, values):
    """Écrit un répertoire Criterion minimal ``<banc>/new/estimates.json``."""
    for name, value in values.items():
        path = Path(directory, name, "new", "estimates.json")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps({"median": {"point_estimate": value}}))


def noisy(rng, value, sigma=0.06):
    return value * math.exp(rng.gauss(0.0, sigma))


class Campaign:
    """Campagne synthétique en tours alternés, écrite sur disque."""

    def __init__(self, root, rounds=4, seed=0, sigma=0.06, slowdown=None, spikes=()):
        rng = random.Random(seed)
        slowdown = slowdown or {}
        self.base = Path(root, "base")
        self.head = Path(root, "tete")
        for tour in range(1, rounds + 1):
            base = {name: noisy(rng, value, sigma) for name, value in SCALES.items()}
            head = {
                name: noisy(rng, value * slowdown.get(name, 1.0), sigma)
                for name, value in SCALES.items()
            }
            # Voisin bruyant : une mesure isolée perturbée de +35 % dans ce tour.
            for spike_tour, name in spikes:
                if spike_tour == tour:
                    head[name] *= 1.35
            write(self.base / f"tour-{tour}", base)
            write(self.head / f"tour-{tour}", head)


def run(argv, summary=None):
    """Lance ``main`` en capturant la sortie ; renvoie (code, texte)."""
    out = io.StringIO()
    env = {"GITHUB_STEP_SUMMARY": str(summary)} if summary else {}
    with mock.patch.dict(os.environ, env, clear=False), contextlib.redirect_stdout(out):
        if not summary:
            os.environ.pop("GITHUB_STEP_SUMMARY", None)
        code = compare_bench.main([str(arg) for arg in argv])
    return code, out.getvalue()


class DecisionRule(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_pure_noise_passes(self):
        """Bruit de 6 % par mesure et voisin bruyant isolé : aucun échec sur 40 campagnes."""
        for seed in range(40):
            with self.subTest(seed=seed):
                root = self.root / f"bruit-{seed}"
                campaign = Campaign(root, seed=seed, spikes=[(2, "GasLib-582/gerg_direct_cold")])
                code, text = run([campaign.head, "--base", campaign.base])
                self.assertEqual(code, 0, text)

    def test_spike_failed_single_comparison(self):
        """Témoin : la même perturbation isolée suffisait à faire échouer l'ancienne règle (+20 % sur un tour)."""
        campaign = Campaign(self.root, seed=3, sigma=0.0, spikes=[(1, "GasLib-582/gerg_direct_cold")])
        base = compare_bench.medians(campaign.base / "tour-1")
        head = compare_bench.medians(campaign.head / "tour-1")
        self.assertTrue(any(head[n] / base[n] > 1.20 for n in base))
        code, text = run([campaign.head, "--base", campaign.base])
        self.assertEqual(code, 0, text)

    def test_clear_regression_fails(self):
        """+40 % sur un seul banc, avec le même bruit : échec, et sur ce banc seulement."""
        name = "GasLib-582/gerg_direct_cold"
        for seed in range(10):
            with self.subTest(seed=seed):
                campaign = Campaign(self.root / f"reg-{seed}", seed=seed, slowdown={name: 1.40})
                code, text = run([campaign.head, "--base", campaign.base])
                self.assertEqual(code, 1, text)
                flagged = [line.split(":")[0] for line in text.splitlines() if "RÉGRESSION" in line]
                self.assertEqual(flagged, [name])

    def test_noisy_nanosecond_bench_passes(self):
        """Banc de 25 ns à +30 % dans tous les tours : sous le plancher de 10 ns, il passe."""
        name = "gerg_local_ternary_table/cache_hit"
        campaign = Campaign(self.root, sigma=0.03, slowdown={name: 1.30})
        code, text = run([campaign.head, "--base", campaign.base])
        self.assertEqual(code, 0, text)
        # Témoin : le même rapport sur un banc de quelques microsecondes échoue.
        control = Campaign(self.root / "temoin", sigma=0.03,
                           slowdown={"gerg_direct/5_components": 1.30})
        code, text = run([control.head, "--base", control.base])
        self.assertEqual(code, 1, text)

    def test_missing_base_passes_with_warning(self):
        campaign = Campaign(self.root)
        empty = self.root / "vide"
        empty.mkdir()
        for argv in (
            [campaign.head],
            [campaign.head, "--base", self.root / "absente"],
            [campaign.head, "--base", empty],
        ):
            with self.subTest(argv=argv):
                code, text = run(argv)
                self.assertEqual(code, 0, text)
                self.assertIn("avertissement : base absente", text)
                self.assertIn("initial median", text)

    def test_global_drift_fails(self):
        """+12 % partout : aucun banc ne dépasse 25 %, la garde de moyenne géométrique échoue."""
        campaign = Campaign(self.root, sigma=0.01, slowdown={name: 1.12 for name in SCALES})
        code, text = run([campaign.head, "--base", campaign.base])
        self.assertEqual(code, 1, text)
        self.assertNotIn("RÉGRESSION", text)
        self.assertIn("moyenne géométrique", text)

    def test_renamed_bench_warns(self):
        campaign = Campaign(self.root, sigma=0.0)
        for tour in campaign.head.iterdir():
            (tour / "sparse_saddle" / "solve" / "10000").rename(tour / "sparse_saddle" / "solve" / "20000")
        code, text = run([campaign.head, "--base", campaign.base])
        self.assertEqual(code, 0, text)
        self.assertIn("sparse_saddle/solve/10000 mesuré seulement côté base", text)
        self.assertIn("sparse_saddle/solve/20000 mesuré seulement côté candidat", text)

    def test_single_directory_layout_and_summary(self):
        """Ancienne forme ``candidat --base base`` sans tours, et tableau du résumé GitHub."""
        base, head = self.root / "base", self.root / "candidat"
        write(base, {"a/x": 1000.0, "a/y": 2000.0})
        write(head, {"a/x": 1500.0, "a/y": 2000.0})
        summary = self.root / "resume.md"
        code, text = run([head, "--base", base], summary=summary)
        self.assertEqual(code, 1, text)
        table = summary.read_text()
        self.assertIn("| `a/x` | 1.00 µs | 1.50 µs | +50.0% | 1/1 |", table)
        self.assertIn("bloquant", table)

    def test_non_blocking_reports_without_failing(self):
        name = "GasLib-582/gerg_direct_cold"
        campaign = Campaign(self.root, slowdown={name: 1.40})
        summary = self.root / "resume.md"
        code, text = run([campaign.head, "--base", campaign.base, "--non-bloquant"], summary=summary)
        self.assertEqual(code, 0, text)
        self.assertIn("::warning::", text)
        self.assertIn("non bloquant", summary.read_text())


if __name__ == "__main__":
    unittest.main()
