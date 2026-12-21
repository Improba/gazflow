from copy import deepcopy
import unittest
from lecture import compare, compact, dates, DAY, NETWORK, SCHEDULES


class Reading(unittest.TestCase):
    def setUp(self):
        self.document = dict(request=dict(duration_s=14*DAY, output_times_s=dates(14),
            solver_options=dict(step_control=dict(adaptive=False,max_seconds=600))))
        self.times = compact(self.document)['request']['output_times_s']
        rows = [dict(time_s=t,pressure_pa_abs={'a':50.},inlet_mass_flow_kg_s={'b':1.},
                     outlet_mass_flow_kg_s={'b':1.},linepack_kg=10.) for t in dates(14)]
        self.full = dict(network_sha256=NETWORK,result=dict(
            model_stamp=dict(boundaries_sha256=SCHEDULES[0]),status='converged',output_mode='all_steps',last_accepted_time_s=14*DAY,accepted_step_count=len(rows),
            summary=dict(node_pressure_limits=dict(violated_steps=0,bounded_nodes=135,
                    coverage=dict(complete=len(rows),missing=0,partial=0)),
                         residual=dict(coverage=dict(complete=len(rows)),signed_kg=0.)),
            accepted_steps=rows))
        self.view = deepcopy(self.full)
        self.view['result'].update(last_accepted_time_s=14*DAY,output_mode='requested',
            model_stamp=dict(boundaries_sha256=SCHEDULES[1]),
            accepted_steps=[deepcopy(row) for row in rows if row['time_s'] in self.times])

    def test_calendar(self):
        self.assertEqual(len(self.times),588)
        self.assertTrue(set(range(3600,14*DAY+1,3600)) <= set(self.times))
        self.assertEqual(self.document['request']['output_times_s'],dates(14))
        self.assertTrue(compare(self.full,self.view,self.times)['passed'])

    def test_no_silent_change(self):
        for key in ('pressure','balance','mass','stamp','calendar','dates'):
            other = deepcopy(self.view)
            r = other['result']
            if key=='pressure':
                r['summary']['node_pressure_limits']['violated_steps'] = 1
            if key=='balance':
                r['summary']['residual']['signed_kg'] = .002
            if key=='mass':
                r['accepted_steps'][17]['linepack_kg'] += 11
            if key=='stamp':
                r['model_stamp']['engine'] = 'another'
            if key=='calendar':
                r['model_stamp']['boundaries_sha256'] = '8'*64
            if key=='dates':
                r['accepted_steps'].pop(42)
            with self.assertRaises(ValueError):
                compare(self.full,other,self.times)
