import unittest
from reference import C, P, M0, T, acoustic, characteristics, crossing, drag, ramp, maxima


class Wave(unittest.TestCase):
    def test_arrival_and_choice(self):
        self.assertEqual(acoustic(0),(P,0.,M0))
        self.assertEqual(acoustic(4)[0],P)
        self.assertEqual(acoustic(T)[0],C['close_below_pa'])
        self.assertGreater(acoustic(8)[0],C['unreachable_below_pa'])
        self.assertEqual(acoustic(8)[0],P-500)
        self.assertEqual(ramp(8),(1000,2750))

    def test_six_minute_readings(self):
        points=list(enumerate([10,10,12,14,16,16]))
        self.assertEqual(crossing(((m*60,-v) for m,v in points),-13),150)
        self.assertIsNone(crossing(((m*60,-v) for m,v in points),-17))

    def test_characteristic_translation_at_zero_drag(self):
        trace=characteristics(16,False)
        errors=maxima(trace,{t:acoustic(t) for t in trace})
        self.assertEqual(errors['pressure_pa'],0)
        self.assertLess(errors['flow_kg_s'],1e-12)
        self.assertLess(errors['stock_kg'],1e-10)

    def test_friction_dissipates_and_reverses(self):
        for q in [1e-9,0.02,1.0]:
            self.assertLess(drag(q,18.75),0)
            self.assertEqual(drag(-q,18.75),-drag(q,18.75))
        self.assertEqual(drag(0,18.75),0)


if __name__ == '__main__':
    unittest.main()
