import copy
import unittest

import maillage11 as grid


def point(t, mass):
    data = {field: dict.fromkeys(names, 0.) for field, names in grid.FIELDS.items()}
    return dict(data, time_s=t, stock_kg=mass)


def sample():
    model = dict(eos="ideal_gas", friction="nikuradse", convective_term=False,
                 quality=False, thermal=False,
                 reference_conditions=dict(pressure_pa=101325, temperature_k=273.15))
    solver = dict(integrator="tr_bdf2", max_iterations=80, relative_tolerance=1e-10,
                  continuity_tolerance=1e-12, step_control=dict(adaptive=False, max_seconds=300))
    stamp = dict(network_sha256=grid.NETWORK, boundaries_sha256=grid.PLANS["peak"],
                 eos_evaluation="direct", solver_options=solver, model_options=model)
    return dict(variant="peak", step_s=300, cells_per_pipe=28, size=11, stamp=stamp,
                series=[point(300*i, 100.) for i in range(289)], hours=list(range(1, 25)),
                balance=dict(accepted_steps=288, last_accepted_time_s=86400),
                outcome=dict(initial_equilibrium=True, rejected=0, reductions=[]),
                initial_kg=100., final_kg=100., margins=dict.fromkeys(grid.MARGINS, [100., 0.]))


class Checks(unittest.TestCase):
    def test_refuse_drift(self):
        row = sample()
        grid.validate(row)
        for edit in (
            lambda r: r["stamp"].update(boundaries_sha256=grid.PLANS["outage"]),
            lambda r: r["outcome"].update(rejected=1),
            lambda r: r["series"][10].update(time_s=2900),
            lambda r: r["margins"].pop("N01/max_pa"),
            lambda r: r["series"][10]["flow_kg_s"].pop("V01_N01_N03"),
            lambda r: r["series"][100]["pressure_pa"].update(N01=float("nan")),
            lambda r: r["stamp"]["solver_options"].update(continuity_tolerance=1e-6),
        ):
            changed = copy.deepcopy(row)
            edit(changed)
            with self.assertRaises(ValueError):
                grid.validate(changed)

    def test_common_points_and_initial_offset(self):
        left = sample()
        right = dict(step_s=150, series=[point(150*i, 102.) for i in range(577)])
        right["series"][1]["pressure_pa"]["N01"] = 1000.
        right["series"][4]["pressure_pa"]["N02"] = -5.
        right["series"][6]["stock_kg"] = 101.
        result = grid.differences(left, right, 300)
        self.assertEqual(result["initial_abs_kg"], 2.)
        self.assertEqual(result["maxima"]["change_kg"]["abs"], 1.)
        self.assertEqual(result["maxima"]["pressure_pa"],
                         dict(abs=5., time_s=600, component="N02"))


if __name__ == "__main__":
    unittest.main()
