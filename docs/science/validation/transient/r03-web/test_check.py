import unittest
from check import C,T,P,acoustic,decisions,equilibrium,refinement,LABELS,model,grid,stock_origin,reference_pressure,M0


class Checks(unittest.TestCase):
    def setUp(self):
        self.dt=0.03125
        self.hit=6.65625
        event=dict(event_id='isolate',bracket_start_s=self.hit-self.dt,trigger_time_s=self.hit,
                   action_time_s=self.hit,trigger_value=acoustic(self.hit)[0],tolerance_met=True)
        self.r=dict(events=[event],conditional_monitoring=dict(status='sampled',unresolved_intervals=[]),
                    restart_euler_steps=1,accepted_steps=[
                        dict(time_s=t,pressure_pa_abs={'end':acoustic(t)[0]}) for t in (self.hit-self.dt,self.hit)])

    def test_decision(self):
        self.assertEqual(decisions(self.r,C['close_below_pa'],self.dt,True),(self.hit,[]))
        self.assertTrue(decisions(self.r,C['unreachable_below_pa'],self.dt,False)[1])

    def test_false_positive(self):
        self.r['events'][0]['tolerance_met']=False
        self.assertTrue(decisions(self.r,C['close_below_pa'],self.dt,True)[1])

    def test_unresolved(self):
        self.r['conditional_monitoring']['status']='unresolved'
        self.assertTrue(decisions(self.r,C['close_below_pa'],self.dt,True)[1])

    def test_incomplete_equilibrium(self):
        self.assertRaises(KeyError,equilibrium,self.r)
        self.r['initial_equilibrium']={'is_equilibrium':False}
        self.assertFalse(equilibrium(self.r))

    def test_wrong_sensor(self):
        self.r['events'][0]['trigger_value']=P
        self.assertTrue(decisions(self.r,C['close_below_pa'],self.dt,True)[1])


    def test_calendar_after_action(self):
        times=[i/8 for i in range(1,55)]+[6.8125+i/8 for i in range(7)]+[8-i*7/64 for i in range(3,-1,-1)]
        self.assertEqual(len(times),65)
        grid(times,.125,6.75)
        for bad in [times[:54]+times[55:],times[:4]+times[5:],times+[8],times[:-1]]:
            self.assertRaises(ValueError,grid,bad,.125,6.75)
        self.assertRaises(ValueError,grid,times,.125,8)
        grid([i/8 for i in range(1,65)],.125,8)

    def test_initial_stock_is_not_a_published_observation(self):
        def extrema(v):
            return dict(min=dict(time_s=0,value=v),max=dict(time_s=0,value=v),
                        coverage=dict(complete=1,missing=0,partial=0))
        initial=dict(linepack_kg=dict(min=None,max=None,coverage=dict(complete=0,missing=1,partial=0)),
                     pipe_pressure_pa_abs=extrema(P))
        rec=stock_origin(initial)
        self.assertIsNone(rec['published_ok'])
        self.assertEqual(rec['estimated_from_pipe_pressure_kg'],[M0,M0])
        initial['linepack_kg']['coverage']['missing']=0
        self.assertRaises(ValueError,stock_origin,initial)
        initial['linepack_kg']=extrema(M0)
        self.assertTrue(stock_origin(initial)['published_ok'])
        initial['linepack_kg']=extrema(M0+1)
        self.assertFalse(stock_origin(initial)['published_ok'])

    def test_pressure_after_action_between_reference_times(self):
        t=8-1/256
        ref={8-1/128:(10,0,0),8:(8,0,0)}
        self.assertEqual(reference_pressure(t,ref,6.75),(9.,(10,8)))
        self.assertRaises(ValueError,reference_pressure,t,ref,8)
        self.assertRaises(KeyError,reference_pressure,t,{8:(9,0,0)},6.75)

    def test_refinement(self):
        def row(x): return dict(common={k:dict(absolute=x) for k in LABELS},delay_s=x,retained_error_kg=x)
        self.assertFalse(refinement(row(1),row(.6),True))
        self.assertEqual(len(refinement(row(1),row(.60001),True)),5)


if __name__=='__main__':
    unittest.main()
