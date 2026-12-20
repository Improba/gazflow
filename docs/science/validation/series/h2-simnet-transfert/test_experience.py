import csv
import io
from pathlib import Path
import tempfile
import unittest
from zipfile import ZipFile

from audit_simnet import NOMINAL
from experience import (ATMOSPHERE_MPA, COLUMNS, START_BAND_MS, csv_projection, evaluate,
                        flow_shape, member, predict, quantile)


def archive_csv(rows):
    out = io.StringIO()
    writer = csv.writer(out)
    writer.writerow(COLUMNS)
    for t, pressure, hidden in rows:
        writer.writerow([t, pressure, *([0] * 11), hidden])
    out.seek(0)
    return out


class ProjectionTests(unittest.TestCase):
    def test_reserved_target_does_not_enter_projection(self):
        rows = [(0, 0.3, 'masqué'), (0.9, 0.4, 'autre cible')]
        visible, truth = csv_projection(archive_csv(rows), 900, 2, include_target=False)
        changed, _ = csv_projection(archive_csv([(0, .3, -3000), (0.9, .4, 3000)]),
                                    900, 2, include_target=False)
        self.assertEqual(visible, [[0, 0.3], [900, 0.4]])
        self.assertEqual(changed, visible)
        self.assertEqual(truth, [])
        with self.assertRaises(ValueError):
            csv_projection(archive_csv(rows), 900, 2, include_target=True)

    def test_irregular_clock_and_missing_row_rejected(self):
        with self.assertRaisesRegex(ValueError, 'Horloge'):
            csv_projection(archive_csv([(0, 0.3, 0), (1.0, 0.4, 0)]), 900, 2, False)
        with self.assertRaisesRegex(ValueError, 'incomplète'):
            csv_projection(archive_csv([(0, 0.3, 0)]), 900, 2, False)

    def test_no_published_member_substitution(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parent) as temp:
            path = Path(temp) / 'archive.zip'
            with ZipFile(path, 'w') as archive:
                archive.writestr('H2-SimNet-Dataset/normality-scenarios/csv/normality_gest_up.csv', 'substitution')
                archive.writestr(NOMINAL + 'normality_gest_center.csv', 'autre scénario')
            with ZipFile(path) as archive, self.assertRaisesRegex(ValueError, 'dupliquées'):
                member(archive, 'up')

    def test_selects_brut_copy_beside_matlab_exporter(self):
        with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parent) as temp:
            path = Path(temp) / 'archive.zip'
            filename = 'normality_gest_up.csv'
            primary = NOMINAL + filename
            duplicate = NOMINAL.removesuffix('normality_datasets/') + filename
            with ZipFile(path, 'w') as archive:
                archive.writestr(primary, 'même export')
                archive.writestr(duplicate, 'même export')
            with ZipFile(path) as archive:
                self.assertEqual(member(archive, 'up').filename, primary)


class EstimateTests(unittest.TestCase):
    def test_pressure_law_sign_and_critical_linear_limit(self):
        self.assertEqual(flow_shape(ATMOSPHERE_MPA), 0)
        self.assertLess(flow_shape(0.08), 0)
        self.assertGreater(flow_shape(0.11), 0)
        self.assertAlmostEqual(flow_shape(0.6), 2 * flow_shape(0.3))

    def test_only_training_sets_gain_and_predictor_is_causal(self):
        earlier = [[0, .2, 2 * flow_shape(.2)], [900, .3, 2 * flow_shape(.3)]]
        later = [[START_BAND_MS, .4, 2 * flow_shape(.4) + .1]]
        up = [[0, .29], [900, .4]]
        predicted = predict(earlier + later, up)
        self.assertAlmostEqual(predicted['factor'], 2)
        self.assertAlmostEqual(predicted['half_width_kg_s'], .1)
        self.assertFalse(predicted['predictions'][0][2])
        self.assertTrue(predicted['predictions'][1][2])
        altered = predict(earlier + later, [[0, .29], [900, .1]])
        self.assertEqual(predicted['predictions'][0], altered['predictions'][0])

    def test_peak_coverage_is_separate_and_max_gate_is_fixed(self):
        estimates = {'half_width_kg_s': .2,
                     'predictions': [[i, i if i != 19 else i - .6, False] for i in range(20)]}
        verdict = evaluate(estimates, [[i, float(i)] for i in range(20)], [[0, .2, 0.]])
        self.assertEqual(verdict['global']['coverage'], .95)
        self.assertEqual(verdict['peaks']['count'], 3)
        self.assertFalse(verdict['checks']['peak_coverage'])
        self.assertFalse(verdict['checks']['max_abs_kg_s'])
        self.assertFalse(verdict['passed'])
        with self.assertRaises(ValueError):
            evaluate(estimates, [[0, float('nan')]], [[0, .2, 0.]])

    def test_quantile_uses_upper_order_statistic(self):
        self.assertEqual(quantile(range(20), .9), 17)
        self.assertEqual(quantile(range(20), .9, conformal=True), 18)


if __name__ == '__main__':
    unittest.main()
