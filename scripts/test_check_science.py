"""Reject table drift and links to missing sections."""

import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import check_science as science


class TestScience(unittest.TestCase):
    def test_vessel_times_and_reading_consistency(self):
        self.assertIn("3.280", science.vessel_passage_table())
        for defect in ("time", "tolerance", "verdict"):
            data = science.read(science.VESSEL / "etude/mesures.json")
            if defect == "time":
                data["rapide"][0]["adiabatic"]["tau"] = float("nan")
            elif defect == "tolerance":
                data["numerique"]["ecart_max"] = 1e-7
            else:
                data["lente"][-1]["isothermal"]["compatible"] = False
            with patch.object(science, "read", return_value=data), self.assertRaises(ValueError):
                science.vessel_passage_table()

    def test_public_timings(self):
        science.check_tables(False)
        read = science.read
        for dataset, error in (("pool66.json", "GasLib-135"), ("combine.json", "GasLib-4197")):
            def altered(path):
                data = read(path)
                if path.name == dataset:
                    if dataset == "pool66.json":
                        data["main"]["duration_ms"]["values"] = [9999] * data["pairs"]
                    else:
                        data["runs"]["75"]["elapsed_s"] += 1
                return data

            with self.subTest(dataset=dataset), patch.object(science, "read", altered):
                with self.assertRaisesRegex(ValueError, error):
                    science.check_tables(False)

    def test_public_workload_cannot_change_behind_rounded_numbers(self):
        for file, path, value in (
            ("pool66.json", ("identity", "simulated_seconds"), 43200),
            ("pool66.json", ("identity", "station_modes_at_end", "compressorStation_1"), "active"),
            ("combine.json", ("time", "gap_pa"), 5),
            ("combine.json", ("runs", "75", "balance_kg"), float("nan")),
            ("combine.json", ("runs", "75", "stock_change_kg"), -0.05),
            ("combine.json", ("runs", "75", "origin_sha256"), "unrelated"),
        ):
            original = science.read

            def altered(filename):
                data = original(filename)
                if filename.name == file:
                    current = data
                    for part in path[:-1]:
                        current = current[part]
                    current[path[-1]] = value
                return data

            with self.subTest(path=path), patch.object(science, "read", altered):
                with self.assertRaises(ValueError):
                    science.public_passages(science.ROOT)

    def test_swapped_public_results_and_units(self):
        original = Path.read_text
        for filename, a, b in (
            ("README.md", "3.450 s", "1,169 s"),
            ("README.md", "**GasLib-135**", "**GasLib-4197**"),
            ("docs/performance.md", "2.644", "3.792"),
            ("docs/performance.md", "1 169 s", "1 556 s"),
            ("docs/performance.md", "3.450 s", "3.450 ms"),
            ("docs/performance.md", "0.042", "0.809"),
            ("docs/performance.md", "<!-- fin:GasLib-135 -->", ""),
            ("docs/science/validation/transient/c05/pilotage60/README.md", "1.874", "1.940"),
        ):
            def altered(path, *args, **kwargs):
                text = original(path, *args, **kwargs)
                if path == science.ROOT / filename:
                    self.assertIn(a, text)
                    return text.replace(a, "#swap#").replace(b, a).replace("#swap#", b) if b else text.replace(a, "")
                return text

            with self.subTest(file=filename, value=a), patch.object(Path, "read_text", altered):
                with self.assertRaises(ValueError):
                    science.check_tables(False)

    def test_public_coverage(self):
        science.check_coverage(science.ROOT)
        for file, before, after in (
            ("docs/plans/essais-reprise.md", "22 reproducible workflows", "12 reproducible workflows"),
            ("docs/plans/parite-donnees-publiques.md", "R21 Accident · open", "R21 Accident · reference case"),
            ("docs/plans/parite-donnees-publiques.md", "R08 Scale · reference case", "R08 Scale"),
            ("docs/plans/plan-implementation-simone.md", "**R08** · F2", "**R08** · F1"),
            ("docs/comparison.md", "| 7 of 8 |", "| 8 of 8 |"),
            ("docs/comparison.md", "22 reproducible workflows", "23 reproducible workflows"),
        ):
            with self.subTest(file=file, before=before):
                path = science.ROOT / file
                original = Path.read_text
                altered = original(path).replace(before, after)
                self.assertNotEqual(altered, original(path))

                def read(p, *args, **kwargs):
                    return altered if p == path else original(p, *args, **kwargs)

                with patch.object(Path, "read_text", read), self.assertRaises(ValueError):
                    science.check_coverage(science.ROOT)

    def test_recharge_report(self):
        self.assertIn("6.178 s", science.inventory_table())
        original = science.read
        for defect in ("input", "time", "tolerance"):
            data = original(science.INVENTORY / "grilles.json")
            if defect == "input":
                data["records"][-1]["input_sha256"] = "0"*64
            elif defect == "time":
                data["median_cli_s"] = 0.
            else:
                data["records"][0]["b13"]["gaps"]["linepack_kg"]["threshold"] = 100
            with patch.object(science, "read", side_effect=lambda p: data if p.name == "grilles.json" else original(p)):
                with self.assertRaises(ValueError):
                    science.inventory_table()

    def test_inventory_sampling(self):
        data = science.read(science.VALIDATION / "transient/b13/pointes/mesures.json")
        self.assertIn("139.64 kg", science.stock_chart(data))
        window = data["inventory_window"]
        window["linepack_kg"][31] += 1
        with self.assertRaises(ValueError):
            science.stock_chart(data)
        window["linepack_kg"].pop()
        with self.assertRaises(ValueError):
            science.stock_chart(data)

    def test_figures_detect_stale_output(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder)
            figures = {"triangle.svg": science.triangle_chart(science.triangle_deviations())}
            science.check_figures(target, figures, write=True)
            science.check_figures(target, figures)
            (target / "triangle.svg").write_text("<svg/>")
            with self.assertRaises(ValueError):
                science.check_figures(target, figures)

    def test_triangle_rejects_impossible_count(self):
        data = science.triangle_deviations()
        data["p2_bar_abs"]["within_reading"] = 50
        with self.assertRaises(ValueError):
            science.triangle_chart(data)

    def test_duration_excludes_warmup_and_requires_pairs(self):
        data = science.read(science.VALIDATION / "benchmarks/d14-full-networks/reemploi.json")
        expected = science.duration_chart(data)
        self.assertIn("11.026 s", expected)
        self.assertIn("10.072 s", expected)
        for row in data["rows"]:
            if row[0] == 0:
                row[2] = 100000
        self.assertEqual(expected, science.duration_chart(data))
        data["rows"].pop()
        with self.assertRaises(ValueError):
            science.duration_chart(data)

    def test_replication_requires_both_outputs_and_all_thresholds(self):
        rows = science.read(science.VALIDATION / "transient/replication/mesures.json")
        for changed in (rows[:-1], rows + [rows[0]]):
            with patch.object(science, "read", return_value=changed), self.assertRaises(ValueError):
                science.replication_table()
        for key, value in [("step_kg", 1.01e-8), ("cumulative_kg", float("nan"))]:
            with patch.dict(rows[0]["max_abs"], {key: value}), patch.object(
                science, "read", return_value=rows
            ), self.assertRaises(ValueError):
                science.replication_table()

    def test_coupled_rejects_bad_scores(self):
        original = science.read
        report = original(science.VALIDATION / "series/d02-dynamic/coupled-result.json")
        row = report["reports"]["window"]["flow_kg_s"]
        for key, value in [("max_abs", 0.51), ("covered", 284), ("common_mae", row["previous_snapshot_mae"])]:
            with patch.dict(row, {key: value}), patch.object(
                science, "read", side_effect=lambda path: report if path.name == "coupled-result.json" else original(path)
            ), self.assertRaises(ValueError):
                science.coupled_table()

    def test_vessel_rejects_moved_marker_or_wrong_count(self):
        points = science.read(science.VESSEL / "points.json")
        report = science.read(science.VESSEL / "comparaison.json")
        self.assertIn("Slow blowdown", science.vessel_chart(points, report))
        points["slow"]["centers"][0][1] += 10
        with self.assertRaises(ValueError):
            science.vessel_chart(points, report)
        report["fast"]["adiabatic"]["expanded"] = 49
        with patch.object(science, "read", return_value=report), self.assertRaises(ValueError):
            science.vessel_table()

    def test_reserves_reject_tampered_key_and_mismatched_comparison(self):
        record = science.read(science.ROOT / "docs/testing/observation-prevision-r12-reserves.json")
        with patch.object(science, "read", return_value=record):
            with patch.dict(record, {"sha256_keys": "0"*64}), self.assertRaises(ValueError):
                science.reserve_table()
            with patch.dict(record["runs"][0][1]["fixture"], {"phase_minutes": -1}), self.assertRaises(ValueError):
                science.reserve_table()

    def test_demand_rejects_lost_pairs_or_negative_error(self):
        data = science.read(science.ROOT / "docs/testing/forecast-d03/variation-odre.json")
        case = data["sensitivity"]["distribution-idf"]
        with patch.object(science, "read", return_value=data):
            with patch.dict(case["all"], {"pairs": 7247}), self.assertRaises(ValueError):
                science.demand_table()
            with patch.dict(case["peaks"]["variation"], {"mae_mwh": -1}), self.assertRaises(ValueError):
                science.demand_table()

    def test_sonic_rejects_different_support_or_unbalanced_energy(self):
        record = science.read(science.NITROGEN / "amorcage/raffinement-heos.json")
        variant = record[-1]["modes"]["growing"]
        with patch.object(science, "read", return_value=record):
            with patch.dict(variant["errors"][0], {"pairs": 9}), self.assertRaises(ValueError):
                science.sonic_arrivals_table()
            with patch.dict(variant["relative_residuals"], {"j": 1e-7}), self.assertRaises(ValueError):
                science.sonic_refinement_table(True)

    def test_scoped_replacement(self):
        before = "Avant\n<!-- chiffres:stock -->\n"
        after = "\n<!-- fin:stock -->\nAprès"
        self.assertEqual(
            science.update_block(before + "ancien" + after, "stock", "nouveau"),
            before + "nouveau" + after,
        )
        for text in (before, after, after + before, before + before + after):
            with self.assertRaises(ValueError):
                science.update_block(text, "stock", "nouveau")

    def test_read_only_rejects_stale_table(self):
        with (
            tempfile.TemporaryDirectory() as d,
            patch.object(science, "HYDROGEN", Path(d)),
        ):
            page = Path(d) / "README.md"
            original = "<!-- chiffres:pression -->\nvaleur périmée\n<!-- fin:pression -->\n<!-- chiffres:stock -->\n<!-- fin:stock -->"
            page.write_text(original)
            with (
                patch.object(science, "pressure_table", return_value="nouvelle valeur"),
                patch.object(science, "stock_table", return_value="stock"),
                patch.object(science, "ROOT", Path(d)),
                patch.object(science, "public_passages", return_value=[]),
            ):
                with self.assertRaisesRegex(ValueError, "Table differs"):
                    science.check_tables(False)
            self.assertEqual(page.read_text(), original)

    def test_blind_series_cannot_gain_an_untested_peak(self):
        report = science.read(science.VALIDATION / "series/eng2s-d02/resultats.json")
        report["models"]["dynamic"]["peak"] = {"count": 1}
        with patch.object(science, "read", return_value=report):
            with self.assertRaisesRegex(ValueError, "EnG2S holdout set"):
                science.eng2s_table()

    def test_censored_passages_are_not_counted_as_pairs(self):
        report = science.read(science.NITROGEN / "trajet/delais.json")
        report["summary"][0]["counts"]["paired"] += 1
        with patch.object(science, "read", return_value=report):
            with self.assertRaisesRegex(ValueError, "observable crossings"):
                science.delay_table()

    def test_mass_rejects_relabelled_failure(self):
        data = science.read(science.VALIDATION / "nominations/c12-day582/bilans.json")
        data[1]["accepted"] = True
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "GasLib-582 balance"):
                science.mass_table()

    def test_fuel_cannot_be_charged_twice(self):
        cost = science.read(science.VALIDATION / "nominations/c12-day582/cost.json")
        days = science.read(science.VALIDATION / "nominations/c12-day582/bilans.json")
        cost["hold"]["gas_purchase_eur"] += cost["hold"]["fuel_part_eur"]
        with patch.object(science, "read", side_effect=[cost, days]):
            with self.assertRaisesRegex(ValueError, "Costs inconsistent"):
                science.energy_table()

    def test_scaling_rejects_repeated_pair(self):
        report = science.read(science.VALIDATION / "benchmarks/d14-full-networks/parallele.json")
        report["rows"][-1] = report["rows"][0]
        with patch.object(science, "read", return_value=report):
            with self.assertRaisesRegex(ValueError, "parallel benchmark"):
                science.scaling_table()

    def test_service_rejects_mislabelled_balance(self):
        data = science.read(science.VALIDATION / "transient/b14/maillage11.json")
        data["studies"]["outage"]["cases"][0]["residual_kg"] = 1.01e-7
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "Inconsistent decision"):
                science.service_grid_table()

    def test_grid_refinement_requires_the_same_observation_times(self):
        data = science.read(science.VALIDATION / "transient/b14/maillage11.json")
        fine = data["studies"]["peak"]["fine_time_at_300s"]
        fine["maxima"]["pressure_pa"]["time_s"] = 150
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "off-grid"):
                science.service_grid_delta_table()

    def test_hydrogen_rejects_missing_outliers(self):
        data = science.read(science.VALIDATION / "h2-binary-thermophysics/detente-h2/resultats.json")
        data["overall"]["beyond_u"] = 0
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "Inconsistent expansion counts"):
                science.hydrogen_jt_table()

    def test_bukacek_cannot_hide_a_missing_root(self):
        data = science.read(science.VALIDATION / "hydrates-e08/rosee/bukacek/resultats.json")
        data["fonseca"]["unbracketed"] = 0
        with patch.object(science, "read", return_value=data):
            with self.assertRaisesRegex(ValueError, "Bukacek coverage"):
                science.bukacek_tables()

    def test_dew_cannot_mix_sample_sizes(self):
        data = science.read(science.VALIDATION / "hydrates-e08/rosee/bukacek/apparie.json")
        data["fonseca"]["heos"]["count"] = 6
        read = science.read
        with patch.object(science, "read", side_effect=lambda p: data if p.name == "apparie.json" else read(p)):
            with self.assertRaisesRegex(ValueError, "Unpaired"):
                science.paired_dew_table()

    def test_local_references(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            page = root / "fiche.md"
            (root / "modèle.md").write_text("## État du gaz\n")
            page.write_text(
                "[Loi](mod%C3%A8le.md#état-du-gaz)\n```text\n[Ignoré](non.md)\n```\n"
            )
            self.assertEqual(science.check_links(root, [page]), 1)
            for link in ("modèle.md#supprimée", "absent.rs", "../"):
                page.write_text(f"[Source]({link})")
                with self.assertRaisesRegex(ValueError, "Unresolved local links"):
                    science.check_links(root, [page])


if __name__ == "__main__":
    unittest.main()
