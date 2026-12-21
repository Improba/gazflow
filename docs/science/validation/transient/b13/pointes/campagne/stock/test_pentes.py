"""Conserver les témoins négatifs et la chronologie de comparaison."""
from copy import deepcopy
from math import isfinite
from pathlib import Path
from statistics import median
import unittest

from pentes import compare, dates, refine
from stock import DAY, FIELDS, HOUR, read
from test_stock import witness

HERE = Path(__file__).resolve().parent


class Pentes(unittest.TestCase):
    def test_calendar(self):
        for days in (1, 7):
            times = dates(days)
            self.assertEqual(len(times), 156 * days)
            self.assertEqual(times, sorted(set(times)))
            self.assertEqual(times[-1], days * DAY)
            self.assertTrue(all(t % 150 == 0 for t in times))
            self.assertTrue(set(range(600, days*DAY + 1, 600)) <= set(times))
            for day in range(days):
                for hour in (0, 12, 18):
                    self.assertIn(day*DAY + hour*HOUR + 150, times)

    def test_inputs(self):
        initial = witness()
        original = deepcopy(initial)
        updated = refine(initial)
        self.assertEqual(initial, original)
        updated['request']['output_times_s'] = original['request']['output_times_s']
        self.assertEqual(updated, original)
        initial['request']['duration_s'] = DAY - 1
        with self.assertRaises(ValueError):
            refine(initial)

    def test_compare_every_date(self):
        ref = {'result': {'accepted_steps': [dict(time_s=t, pressure_pa_abs={'a': 50.},
                  inlet_mass_flow_kg_s={'b': 1.}, outlet_mass_flow_kg_s={'b': 1.}, linepack_kg=10.)
                  for t in (150, 300)]}}
        trial = deepcopy(ref)
        self.assertTrue(compare([150, 300], trial, ref)['passed'])
        trial['result']['accepted_steps'][0]['outlet_mass_flow_kg_s']['b'] = 1.02
        self.assertFalse(compare([150, 300], trial, ref)['passed'])
        with self.assertRaises(ValueError):
            compare([300], trial, ref)

    def test_published_results(self):
        day = read(HERE / 'pentes.json')
        week = read(HERE / 'semaine-pentes.json')
        uniform = read(HERE / 'semaine.json')
        self.assertEqual(day['engine_sha256'], week['engine_sha256'])
        self.assertEqual(day['engine_sha256'], uniform['engine_sha256'])
        self.assertEqual(len(day['runs']), 4)
        self.assertEqual(len(set(run['input_sha256'] for run in day['runs'])), 1)
        self.assertEqual(day['median_s'], median(r['cli_seconds'] for r in day['runs'][1:]))
        self.assertTrue(uniform['hourly']['passed'])
        self.assertFalse(uniform['common']['passed'])
        self.assertFalse(read(HERE / 'intervalles.json')['600']['passed'])
        for report, count in [(day, 1), (week, 7)]:
            check = report['comparison']
            self.assertTrue(check['passed'])
            for key, threshold in FIELDS.items():
                gap = check['errors'][key]
                self.assertIn(gap['time_s'], dates(count))
                self.assertTrue(isfinite(gap['absolute']) and 0 <= gap['absolute'] <= threshold)
            controls = report['controls'] if count == 1 else report['run']
            self.assertTrue(controls['admissible'])
            self.assertEqual(controls['steps'], len(dates(count)))
        self.assertEqual(len(week['days']), 7)
        self.assertTrue(week['target_met'])
        for day in week['days']:
            self.assertLess(abs(day['stock_vs_initial_kg']), 350)
            self.assertGreater(day['pressure_margin_pa'], 0)
            self.assertEqual(day['station_violations'], 0)
