"""Non-régression numérique et cas négatifs du témoin de paroi."""
import json
import math
import unittest

import numpy as np
from thermique import HERE, BASE, PROTOCOL, REFERENCE, executable, call, raw, prev
from courbes import CHECK, stats


class TestHeat(unittest.TestCase):
    def test_smooth_friction(self):
        with executable() as exe:
            re = [0.,100.,2300.,4000.,1e5]
            product = call(exe,'darcy',raw(0,0,1,2,1,2),raw(len(re),*re))
            np.testing.assert_array_equal(product[:3],[64,64,64])
            for i in [3,4]:
                self.assertAlmostEqual(product[i]/re[i],1/(1.8*math.log10(6.9/re[i]))**2)

    def test_balance_and_censorship(self):
        prev.sealed(HERE/'protocole.md',PROTOCOL)
        reference = json.loads(prev.sealed(BASE/'resultats.json',REFERENCE))
        report = json.loads((HERE/'resultats.json').read_text())
        self.assertEqual(report['protocol_sha256'],PROTOCOL)
        self.assertLess(max(report['midpoint_relative_error'].values()),0.001)
        for key,rows in report['results'].items():
            self.assertEqual([r['cells'] for r in rows],[512,1024,2048])
            for r in rows:
                for unit,flux in r['boundary'].items():
                    self.assertLess(abs(r['residual'][unit]),1e-10*abs(flux))
                self.assertLessEqual(r['max_cfl'],.45)
                self.assertEqual(r['counts']['paired'],42)
                self.assertEqual(sum(r['counts'].values()),55)
                if key=='chauffe':
                    self.assertEqual(r['counts']['both_censored'],13)
                    self.assertEqual(r['pt213_15bar']['kind'],'both_censored')
                    self.assertLess(r['pt212_drop_bar'],18.8)
                    self.assertGreater(r['wall']['j'],0)
                    self.assertEqual(r['outside_pr_j'],0)
                    self.assertTrue(r['passes'])
                    baseline, = (b for b in reference['cases'] if b['law']=='HEOS' and b['initial_pa']==5130000
                                 and b['darcy']==.01 and b['cells']==r['cells'])
                    for metric in ('paired_mae_us','clipped_mae_us'):
                        self.assertLess(r[metric],baseline[metric])
                else:
                    self.assertEqual(r['counts']['observation_censored'],2)
                    self.assertFalse(r['passes'])
                    self.assertEqual(r['wall']['j'],0.)

    def test_incomplete(self):
        for errors in [np.array([]),np.array([np.nan])]:
            with self.assertRaises(ValueError):
                stats(np.array([1]),errors)

    def test_pressure_series(self):
        prev.sealed(HERE/'controle.md',CHECK)
        report = json.loads((HERE/'courbes.json').read_text())
        self.assertEqual(report['protocol_sha256'],CHECK)
        for grid in ('1024','2048'):
            cases = report['results'][grid]
            for case in cases.values():
                self.assertEqual(case['counts'],[186714,118833])
                self.assertEqual(list(case['sensors']),prev.NAMES[1:])
                self.assertNotIn('arrived',case['sensors']['PT216'])
                for field in ('full','arrived'):
                    series = [r[field] for r in case['sensors'].values() if field in r]
                    mae = sum(r['n']*r['mae_bar'] for r in series)/sum(r['n'] for r in series)
                    self.assertAlmostEqual(mae,case[field+'_mae_bar'],8)
            for name in ('constant','rugueux'):
                self.assertLess(cases['chauffe']['arrived_mae_bar'],cases[name]['arrived_mae_bar'])
            self.assertGreater(cases['chauffe']['sensors']['PT207']['arrived']['mae_bar'],
                               cases['constant']['sensors']['PT207']['arrived']['mae_bar'])

    def test_steel(self):
        from acier import STEEL
        from figure import draw
        prev.sealed(HERE/'paroi.md',STEEL)
        report = json.loads((HERE/'acier.json').read_text())
        self.assertEqual(report['protocol_sha256'], STEEL)
        records = report['results']
        self.assertEqual([(r['cells'],r['layers']) for r in records],[(1024,8),(1024,16),(2048,16),(2048,32)])
        for r in records:
            self.assertLess(abs(r['joint_error_j']),1e-9*r['heat_j'])
            self.assertTrue(-10<r['min_change_k']<0)
            self.assertEqual(r['counts'],{'paired':42,'both_censored':13})
            self.assertLess(r['curves']['arrived_mae_bar'],0.22)
        self.assertLess(abs(records[-1]['curves']['arrived_mae_bar']-records[-2]['curves']['arrived_mae_bar']),.01)
        self.assertEqual((HERE/'pressions.svg').read_text(),draw())
