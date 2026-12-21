"""Vérifier raccords, entrées inchangées et témoins négatifs sur 14 jours."""
from copy import deepcopy
from pathlib import Path
import unittest

from pentes import dates, refine
from pilotage.piloter import programme
from quinzaine import CASES, extend
from stock import DAY, DEFICIT_TOLERANCE, FIELDS, SOURCES, TRIANGLE, fixed, mass_profiles, read, variant
from test_stock import witness


def week():
    return refine(fixed(programme(variant(witness(), 2), [2, 4, 6, 8, 10, 12, 13], SOURCES, TRIANGLE), 600))


class Quinzaine(unittest.TestCase):
    def test_blind_extension(self):
        base = week()
        before = deepcopy(base)
        plans = [extend(base, key)['request'] for key in CASES[:4]]
        self.assertEqual(base, before)
        for plan in plans:
            self.assertEqual(plan['duration_s'], 14 * DAY)
            for field, profiles in base['request']['boundary_profiles'].items():
                for node, original in profiles.items():
                    points = plan['boundary_profiles'][field][node]['points']
                    self.assertEqual(points[:len(original['points'])], original['points'])
                    self.assertEqual(len(points), 2 * len(original['points']) - 1)
                    self.assertEqual(points[-1]['time_s'], 14 * DAY)
                    if node not in SOURCES:
                        self.assertEqual(points, plans[0]['boundary_profiles'][field][node]['points'])
        for source in SOURCES:
            self.assertEqual([mass_profiles(p)[source]['points'][15]['value'] for p in plans],
                             [102, 113, 113.5, 113.5])
        self.assertEqual(plans[2]['boundary_profiles'], plans[3]['boundary_profiles'])
        self.assertEqual(plans[2]['output_times_s'], dates(14))
        self.assertEqual(plans[3]['solver_options']['step_control']['max_seconds'], 150)

    def test_demand_departure(self):
        base = week()
        flows = mass_profiles(base['request'])
        sink = flows.pop('sink')
        for index in range(99):
            flows['sink_' + str(index)] = deepcopy(sink)
        original = extend(base, 'prevision600')
        changed = extend(base, 'prevision_ecart600')
        for index in range(99):
            points = mass_profiles(original['request'])['sink_' + str(index)]['points']
            self.assertEqual(points[15]['time_s'], 7.5 * DAY)
            self.assertEqual(points[15]['value'], -110)
            points[15]['value'] = -110.1
        self.assertEqual(changed, original)

    def test_refusals(self):
        broken = week()
        mass_profiles(broken['request'])[SOURCES[0]]['points'][-1]['value'] += 1
        with self.assertRaises(ValueError):
            extend(broken, 'cycle600')
        flat = week()
        mass_profiles(flat['request'])[SOURCES[0]]['points'][-3]['value'] = 110
        with self.assertRaises(ValueError):
            extend(flat, 'prevision600')
        with self.assertRaises(ValueError):
            extend(week(), 'unknown')

    def test_results(self):
        data = read(Path(__file__).with_name('quinzaine.json'))
        self.assertEqual(data['stock_limit_kg'], DEFICIT_TOLERANCE)
        self.assertEqual(data['criteria'], FIELDS)
        for name in CASES:
            row = data['results'][name]
            self.assertTrue(row['admissible'])
            self.assertEqual([d['day'] for d in row['days']], list(range(1, 15)))
            self.assertEqual(row['steps'], 8064 if name.endswith('150') else 2184)
            self.assertGreater(min(d['pressure_margin_pa'] for d in row['days']), 0)
            found = [d['day'] for d in row['days'] if abs(d['stock_vs_initial_kg']) > DEFICIT_TOLERANCE]
            self.assertEqual(row['stock_violations'], found)
            self.assertEqual(found, [] if name in ('prevision150', 'prevision600') else list(range(8, 15)))
            self.assertEqual(row['target_met'], not found)
        for key, threshold in FIELDS.items():
            error = data['comparison']['errors'][key]
            self.assertIn(error['time_s'], dates(14))
            self.assertLessEqual(error['absolute'], threshold)

    def test_replan_after_close(self):
        from reprise import CUTOFF, check_past, recover
        base = week()
        flows = mass_profiles(base['request'])
        sink = flows.pop('sink')
        for index in range(99):
            flows['sink_' + str(index)] = deepcopy(sink)
        summary = dict(initial=dict(linepack_kg=dict(min=dict(value=5000.))))
        rows = [dict(time_s=t, linepack_kg=5000. if t <= CUTOFF else 4100.) for t in dates(14)]
        forecast = dict(result=dict(status='converged', summary=summary, accepted_steps=rows))
        plan = recover(base, forecast)
        original = extend(base, 'prevision_ecart600')
        for node, profile in mass_profiles(plan['request']).items():
            before = mass_profiles(original['request'])[node]['points']
            for prev, current in zip(before, profile['points'], strict=True):
                if node in SOURCES and prev['time_s'] > CUTOFF and prev['time_s'] % DAY == 64800:
                    self.assertNotEqual(prev['value'], current['value'])
                else:
                    self.assertEqual(prev, current)
        replay = deepcopy(forecast)
        replay['result']['accepted_steps'][-1]['linepack_kg'] += 1
        self.assertEqual(check_past(forecast, replay), 1248)
        replay['result']['accepted_steps'][1247]['linepack_kg'] -= 1
        with self.assertRaises(ValueError):
            check_past(forecast, replay)

    def test_recovered_results(self):
        data = read(Path(__file__).with_name('reprise.json'))
        self.assertEqual(data['identical_steps'], len(dates(8)))
        for key in ('reprise600', 'reprise150'):
            trial = data['results'][key]
            self.assertTrue(trial['recovered'])
            self.assertFalse(trial['target_met'])
            self.assertEqual(trial['stock_violations'], [8])
            for day in trial['days'][8:]:
                self.assertLessEqual(abs(day['stock_vs_initial_kg']), DEFICIT_TOLERANCE)
        for key, threshold in FIELDS.items():
            error = data['comparison']['errors'][key]
            self.assertIn(error['time_s'], dates(14))
            self.assertLessEqual(error['absolute'], threshold)
