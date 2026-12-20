from copy import deepcopy
import unittest

import compare_triangle as m


class Comparison(unittest.TestCase):
    def setUp(self):
        def sample(i):
            return dict(dict.fromkeys(m.KEYS,60.), time_s=i*1800, linepack_msm3=1., linepack_kg=750000., balance_kg=0.)
        self.rows=[dict(friction=law, segments_per_pipe=n, dt_s=dt, input_sha256='xyz',
                        accepted_steps=86400//dt,rejected_steps=0,rho_std_kg_m3=.75,max_balance_kg=0.,
                        samples=[sample(i) for i in range(49)]) for law in m.LAWS for n,dt in m.GRIDS]
        self.ref={k:[self.rows[0]['samples'][0][k]]*49 for k in m.KEYS}

    def test_bias_and_peak(self):
        self.rows[0]['samples'][29]['p2_bar_abs']-=.5
        a=m.compare(self.rows,self.ref,'xyz')['runs'][0]['deviations']['p2_bar_abs']
        self.assertEqual(a['within_reading'],48)
        self.assertEqual(a['at_s'],29*1800)
        self.assertEqual(a['maximum'],.5)
        self.assertEqual(a['bias'],-.5/49)

    def test_rejects_bad_grids(self):
        for rows in [self.rows[:-1],self.rows[1:]+[self.rows[1]]]:
            with self.assertRaises(ValueError):
                m.compare(rows,self.ref,'xyz')

    def test_rejects_bad_data(self):
        for k,bad in [('time_s',0),('linepack_kg',1.),('pipe_1_sm3_s',float('nan')),('balance_kg',10.)]:
            rows=deepcopy(self.rows)
            rows[-1]['samples'][1][k]=bad
            with self.assertRaises(ValueError):
                m.compare(rows,self.ref,'xyz')
