"""Tests sans corpus des horloges, du service, du stock et de la décision."""
from hashlib import sha256
import json
from unittest import TestCase

from choix import compare, pick
from controle import (BASE, CUT, DT, H21, NODE, OTHER, SAVE, SHA, SPEC, errors, fit,
                      link, prior, ref, score, target)
from mesures import readings


def stream(late=None):
    yield json.dumps(dict(trial="truth", protocol_sha256=SHA))
    for t in range(SAVE+DT, CUT+1, DT):
        p = target("truth", t, 0)[0]
        yield json.dumps(dict(event="sample", time_s=t, p={NODE: p} if t != CUT else late))
    yield '{"event":"complete"}'


class Timings(TestCase):
    def test_future_not_read(self):
        observations = readings(stream())
        self.assertEqual(observations, readings(stream({NODE: -999})))
        self.assertEqual([x["received_s"] for x in observations], [81000, 86100])
        self.assertEqual(fit(observations)["endpoint_pa"], 4790000)

    def test_no_late_row(self):
        obs = readings(stream())
        for t in (CUT+1, obs[1]["at_s"]-1):
            with self.subTest(t=t), self.assertRaises(ValueError):
                fit([obs[0], dict(obs[1], received_s=t)])
        with self.assertRaises(ValueError):
            fit(obs + [dict(obs[1], at_s=CUT, received_s=CUT+300)])

    def test_sensor_bias(self):
        obs = readings(stream())
        with self.assertRaises(ValueError):
            fit([dict(obs[0], pa_abs=obs[0]["pa_abs"]+300), obs[1]])

    def test_unknown_profile(self):
        self.assertEqual(target("truth", H21, 0), (BASE, OTHER, 0.25))
        self.assertEqual(target("estimate", H21, 4790000), (BASE, OTHER, 0.))
        for t in range(CUT, CUT+10801, DT):
            self.assertEqual(target("actual_hold", t, 0), target("actual_quarter", t, 0))
        self.assertEqual(target("actual_quarter", CUT+21600, 0), (4825000., OTHER, 1.25))
        self.assertEqual(target("quarter", CUT+21600, 4790000), (4825000., OTHER, 0.))
        self.assertEqual(target("actual_hold", CUT, 0), target("truth", CUT, 0))

    def test_hidden_pressure(self):
        a = dict(p={NODE: 1., "other": 12.}, q={"a": 1.}, linepack_kg=10.,
                 pipes={"a": [{"mass_flow_kg_s": 1.}]})
        b = dict(a, p={NODE: 500., "other": 14.})
        self.assertEqual(errors(a, b)["max_hidden_pressure_pa"], 2.)

    def test_archive(self):
        raw = json.dumps(dict(at_s=CUT, setpoint_pa=4790000, steady_sha256="steady",
                              readings_sha256="sensor", state=dict(pipes={}))).encode()
        digest = sha256(raw).hexdigest()
        end = dict(saved_archive_sha256=digest, saved_state_sha256="state")
        header = dict(steady_transcript_sha256="steady", archive_sha256=digest,
                      readings_sha256="sensor", initial_state_sha256="state", pipes={})
        link(header, raw, end, "sensor", CUT, 4790000)
        for key in ("archive_sha256", "initial_state_sha256", "readings_sha256", "pipes"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                link(dict(header, **{key: "x"}), raw, end, "sensor", CUT, 4790000)

    def test_compensating_delivery(self):
        series = [1.]*(CUT//DT)
        with self.assertRaises(ValueError):
            ref.check_service({"a": series}, {"a": [1.01, .99] + series[2:]}, DT)

    def test_deficit_and_reset(self):
        row = dict(opening_kg=100., closing_kg=99.99)
        with self.assertRaises(ValueError):
            ref.check_stock(row, row)
        with self.assertRaises(ValueError):
            prior.check_continuity([dict(step_error_kg=1e-10, cumulative_error_kg=1e-10, t=CUT),
                                    dict(step_error_kg=1e-10, cumulative_error_kg=1e-10, t=CUT+DT)])


class Decision(TestCase):
    def test_sensitive_choice(self):
        hold = dict(fuel_kg=50, premium_supply_kg=100)
        raise_ = dict(fuel_kg=12, premium_supply_kg=1100)
        self.assertEqual(compare(hold, raise_, 0.)["dominant"], "quarter")
        result = compare(hold, raise_, .02)
        self.assertEqual(result["minimax"], "hold")
        self.assertIsNone(result["dominant"])
        self.assertAlmostEqual(result["worst_regret_eur"]["hold"], 1.)
        self.assertAlmostEqual(result["worst_regret_eur"]["quarter"], 3.)

    def test_tie(self):
        self.assertIsNone(pick(1e-6, .0001))
        with self.assertRaises(ValueError):
            pick(float("nan"), .0001)

    def test_stock_credit(self):
        a = dict(fuel_kg=50, premium_supply_kg=100, supply_kg=1450, change_kg=400)
        b = dict(fuel_kg=10, premium_supply_kg=1100, supply_kg=1510, change_kg=500)
        forecast = compare(a, b, 0.)
        result = score(a, b, forecast)
        self.assertEqual(result["actual_purchase_difference_eur"], 20.)
        self.assertEqual(result["regrets_eur"]["hold"], 20.)
        with self.assertRaises(ValueError):
            score(a, dict(b, change_kg=0.), forecast)


class FollowUps(TestCase):
    def test_strict_newton(self):
        from mesures import strict_spec
        spec = strict_spec()
        self.assertEqual(spec["relative_tolerance"], 2e-13)
        self.assertEqual(spec["continuity_tolerance"], 1e-14)
        self.assertEqual(spec["base_sha256"], SHA)

    def test_two_pressures_and_flow(self):
        from controle_b import Review
        from mesures_b import B, REVIEW_SHA, readings_b

        def stream_b(late):
            conditions = dict(mass_injection_kg_s={"sink_122": -100})
            yield json.dumps(dict(trial="truth", protocol_sha256=REVIEW_SHA,
                                  schedule=dict(knots=[dict(conditions=conditions)])))
            for t in range(SAVE+DT, CUT+1, DT):
                p, q, d = case.command("truth", t, 0)
                yield json.dumps(dict(event="sample", time_s=t,
                                      p={NODE: p, "innode_382": q} if t != CUT else late,
                                      injections={"sink_122": -100-d} if t != CUT else late))
            yield '{"event":"complete"}'

        case = Review("review2")
        obs = readings_b(stream_b(None))
        self.assertEqual(obs, readings_b(stream_b({NODE: -999})))
        fit_b = case.fit(obs)
        self.assertAlmostEqual(fit_b["endpoint_pa"], B["review2"]["truth_21_pa"]-36)
        self.assertAlmostEqual(fit_b["second_pa"], B["review2"]["truth_18_pa"]-6)
        self.assertAlmostEqual(fit_b["extra_kg_s"], -.199)
        self.assertNotEqual(case.command("estimate", CUT, fit_b["endpoint_pa"])[2],
                            B["review2"]["extra_kg_s"][-1])
        with self.assertRaises(ValueError):
            case.fit([obs[0], dict(obs[1], received_s=CUT+1)])
        with self.assertRaises(ValueError):
            case.fit([dict(r, sink_122_extra_kg_s=3) for r in obs])

    def test_second_sensor_excluded(self):
        a = dict(p={NODE: 1., "innode_382": 100., "other": 12.}, q={"a": 1.},
                 linepack_kg=10., pipes={"a": [{"mass_flow_kg_s": 1.}]})
        b = dict(a, p={NODE: 500., "innode_382": 10., "other": 14.})
        self.assertEqual(errors(a, b)["max_hidden_pressure_pa"], 90.)
        self.assertEqual(errors(a, b, (NODE, "innode_382"))["max_hidden_pressure_pa"], 2.)


class Balances(TestCase):
    def test_signed_cumulative_failure_with_equal_stock(self):
        from decimal import Decimal as D
        from controle import period
        for sign in (-1, 1):
            mismatch = sign * 2e-7
            row = dict(extra=0., supply_kg_s=1., served_kg_s=1., fuel_kg_s=0.,
                       stock_kg=10., cumulative_error_kg=mismatch, step_error_kg=mismatch,
                       external=-D(mismatch)/DT, pipe_flux=-D(mismatch)/DT,
                       shaft_w=0., power_w=0.)
            run = period([row], {"a": [1.]}, 10., 0., D(0), {"a": 1.}, True)
            self.assertCountEqual(run["failures"], ("solver_balance_kg", "summed_errors_kg",
                                                     "independent_defect_kg"))
            self.assertEqual(run["node_defect_kg"], 0.)
            self.assertEqual(run["cell_defect_kg"], mismatch)

    def test_old_residual_limit_reported(self):
        trial = fit(readings(stream()))
        self.assertAlmostEqual(trial["max_residual_pa"], 126 + 2/3)
        self.assertFalse(trial["passes_replan42_residual"])


class Retrospective(TestCase):
    def test_supply_and_pressure_start_from_estimate(self):
        from controle_d import Forecast
        case = Forecast()
        case.second = OTHER + 100
        case.extra = .123
        estimate = BASE - 123
        for plan in ("hold", "quarter"):
            self.assertEqual(case.command(plan, CUT, estimate),
                             case.command("estimate", CUT, estimate))
            self.assertEqual(case.command(plan, CUT+10800, estimate),
                             (BASE, OTHER, .123))
            self.assertEqual(case.command(plan, CUT+21600, estimate)[2], 0.)
            self.assertEqual(case.command("actual_"+plan, CUT+21600, estimate)[2], 1.25)


class ModeComparison(TestCase):
    def test_numeric_residual_does_not_define_mode(self):
        from controle_e import operating_state
        limit = dict(value_si=1e-14, equation="setpoint", subject=None, unit="kilogram_per_second")
        row = dict(modes={str(i): "closed" for i in range(23)},
                   station=dict(active_limits=[limit], mode="compression", active_equation="setpoint",
                                configuration_id="config_2", bypass_direction=None, setpoint=64))
        expected = operating_state(row)
        limit["value_si"] = -2e-14
        self.assertEqual(expected, operating_state(row))
        row["modes"]["1"] = "open"
        self.assertNotEqual(expected, operating_state(row))
        limit["value_si"] = .001
        with self.assertRaises(ValueError):
            operating_state(row)


class Diagnostic(TestCase):
    def test_localize_static_pipe_defect(self):
        from decimal import Decimal as D
        from diagnostic import defect
        start = {"p": [dict(mass_flow_kg_s=-1e-12, density_kg_m3=2.),
                       dict(mass_flow_kg_s=0., density_kg_m3=2.)]}
        row = dict(pipes=start, injections={"exit": -1e-12},
                   station=dict(fuel_kg_s=0.), step_error_kg=DT*1e-12)
        result = defect(start, [row]*3, {"p": D(10)})
        self.assertEqual(result["nodes_kg"], 0.)
        self.assertAlmostEqual(result["cells_kg"], 3*DT*1e-12, places=20)
        self.assertEqual(result["positive_steps"], 3)
