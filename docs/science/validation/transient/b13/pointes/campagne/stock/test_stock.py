from copy import deepcopy
import json
import unittest

from stock import DAY, HOUR, HOURS, SOURCES, TRIANGLE, evaluate, fixed, knots, propose, repeat, search, variant


def profile(middle, initial=100):
    return dict(interpolation="linear", points=[dict(time_s=t, value=q) for t, q in
                ((0, initial), (DAY / 2, middle), (DAY, initial))])


def witness():
    prescribed = {source: profile(100) for source in (*SOURCES, "source_3")}
    prescribed["sink"] = profile(-110, -100)
    return dict(request=dict(duration_s=DAY, output_times_s=HOURS.copy(), initial={"conditions": {}},
                             solver_options={"step_control": {"adaptive": True, "max_seconds": 1800, "relative_tolerance": .0001}},
                             boundary_profiles={"mass_injection_kg_s": prescribed,
                                                "pressure_pa_abs": {"source_1": profile(5.3e6, 5.3e6)}}))


class StockTest(unittest.TestCase):
    def test_candidate_varies_only_four_injections(self):
        base = witness()
        original = deepcopy(base)
        changed = variant(base, 24)
        self.assertEqual(changed, variant(base, 24, list(SOURCES), json.loads(json.dumps(TRIANGLE))))
        profiles = changed["request"]["boundary_profiles"]["mass_injection_kg_s"]
        for source in SOURCES:
            self.assertEqual(knots(profiles[source]), ((0, 100), (18 * HOUR, 124), (DAY, 100)))
            profiles[source] = original["request"]["boundary_profiles"]["mass_injection_kg_s"][source]
        self.assertEqual(changed, original)
        self.assertEqual(base, original)
        with self.assertRaises(ValueError):
            variant(base, 24, ("source_3",), TRIANGLE)

    def test_two_days_keep_boundary_values(self):
        selected = variant(witness(), 24)
        initial = deepcopy(selected)
        extended = repeat(selected)
        request = extended["request"]
        self.assertEqual(request["duration_s"], 2 * DAY)
        self.assertEqual(request["output_times_s"], list(range(HOUR, 2 * DAY + 1, HOUR)))
        for field in initial["request"]["boundary_profiles"]:
            for node, profile in initial["request"]["boundary_profiles"][field].items():
                original = knots(profile)
                twice = knots(request["boundary_profiles"][field][node])
                self.assertEqual(twice[:len(original)], original)
                self.assertEqual(sum(t == DAY for t, _ in twice), 1)
                for time in (0, 1, DAY / 2, 18 * HOUR, DAY - 1, DAY):
                    self.assertEqual(evaluate(original, time), evaluate(twice, DAY + time))
        self.assertEqual(selected, initial)

    def test_seven_days_repeat_without_duplicate_midnights(self):
        selected = variant(witness(), 24)
        replay = repeat(selected, days=7)["request"]
        self.assertEqual(replay["duration_s"], 7 * DAY)
        self.assertEqual(replay["output_times_s"], list(range(HOUR, 7 * DAY + 1, HOUR)))
        points = knots(replay["boundary_profiles"]["mass_injection_kg_s"]["source_2"])
        self.assertEqual(len(points), 15)
        for day in range(7):
            self.assertEqual(evaluate(points, day * DAY), 100)
            self.assertEqual(evaluate(points, day * DAY + 18 * HOUR), 124)

    def test_fixed_step_keeps_solver_tolerances(self):
        base = witness()
        reference = fixed(base, 75)
        self.assertEqual(reference["request"]["solver_options"]["step_control"],
                         {"adaptive": False, "max_seconds": 75, "relative_tolerance": .0001})
        reference["request"]["solver_options"] = base["request"]["solver_options"]
        self.assertEqual(reference, base)

    def test_secant_stays_in_bracket(self):
        self.assertEqual(propose((0, -3), (30, 2)), 18)
        self.assertEqual(propose((0, -3), (30, 1e-6)), 15)
        with self.assertRaises(ValueError):
            propose((0, 2), (30, 3))

    def test_search_rejects_an_inadmissible_amplitude(self):
        def candidate(name, amplitude, nodes, shape):
            return dict(admissible=amplitude < 26, delta_stock_kg=100 * amplitude - 2300)

        trials, amplitude, nodes, shape = search(candidate, -2300)
        self.assertFalse(trials[0]["admissible"])
        self.assertEqual(amplitude, 23)
        self.assertEqual(nodes, SOURCES)
        self.assertEqual(shape, TRIANGLE)


if __name__ == "__main__":
    unittest.main()
