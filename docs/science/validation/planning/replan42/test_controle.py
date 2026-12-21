"""Contrôles sans corpus de la coupure de 24 h et du classement économique."""
import json
from hashlib import sha256
import unittest

from controle import SPEC, DAY, DT, MID, BASE, SAVE, target, link, price, prior, errors, fit
from mesures import readings


class ReplayTests(unittest.TestCase):
    def test_extract_never_reads_beyond_cut(self):
        def stream():
            yield '{"trial":"day1"}'
            for t in range(DT, DAY+1, DT):
                yield json.dumps(dict(event="sample", time_s=t, p={SPEC["node"]: BASE}))
            self.fail("lecture après minuit")
        obs = readings(stream())
        self.assertEqual([o["at_s"] for o in obs], SPEC["measurement_s"])
        self.assertEqual([o["pa_abs"] - BASE for o in obs], SPEC["sensor_noise_pa"])

    def test_fit_and_bias(self):
        obs = [dict(at_s=t, pa_abs=target("day1", t)+noise)
               for t, noise in zip(SPEC["measurement_s"], SPEC["sensor_noise_pa"])]
        result = fit(obs)
        self.assertEqual(result["endpoint_pa"], MID)
        self.assertAlmostEqual(result["max_residual_pa"], 40.)
        obs[1]["pa_abs"] += 300
        with self.assertRaises(ValueError):
            fit(obs)

    def test_clock_gap(self):
        with self.assertRaises(ValueError):
            readings(iter(['{"trial":"day1"}', '{"event":"sample","time_s":300}']))

    def test_continuous_commands(self):
        self.assertEqual(target("day1", SAVE), BASE)
        self.assertEqual(target("day1", DAY), MID)
        self.assertEqual(target("estimate", DAY), MID)
        for t in range(DAY, DAY+10801, DT):
            self.assertEqual(target("hold", t), target("quarter", t))
        self.assertGreater(target("quarter", DAY+10800+DT), target("hold", DAY+10800+DT))

    def test_invalid_archive(self):
        state = dict(at_s=DAY, setpoint_pa=MID, steady_sha256="steady",
                     readings_sha256="readings", state=dict(pipes={"a": []}))
        raw = json.dumps(state).encode()
        digest = sha256(raw).hexdigest()
        end = dict(saved_archive_sha256=digest, saved_state_sha256="state")
        header = dict(trial="hold", steady_transcript_sha256="steady", archive_sha256=digest,
                      readings_sha256="readings", initial_state_sha256="state", pipes={"a": []})
        link(header, raw, end, "readings", DAY)
        for key in ("archive_sha256", "readings_sha256", "initial_state_sha256", "pipes"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                link(dict(header, **{key: "x"}), raw, end, "readings", DAY)
        with self.assertRaises(ValueError):
            link(header, raw+b" ", end, "readings", DAY)

    def test_observed_pressure_excluded(self):
        truth = dict(p={SPEC["node"]: MID, "other": 1.}, q={"a": 1.},
                     pipes={"a": [{"mass_flow_kg_s": 1.}]}, linepack_kg=10.)
        predicted = dict(truth, p={SPEC["node"]: BASE, "other": 3.})
        self.assertEqual(errors(truth, predicted)["max_hidden_pressure_pa"], 2.)

    def test_no_reset(self):
        with self.assertRaises(ValueError):
            prior.check_continuity([dict(step_error_kg=1e-10, cumulative_error_kg=1e-10, t=DAY),
                                    dict(step_error_kg=1e-10, cumulative_error_kg=1e-10, t=DAY+DT)])

    def test_price_direction(self):
        accounts = dict(quarter=dict(net_eur=100), hold=dict(net_eur=110))
        self.assertEqual(price(accounts, 0, 0, .0001)["decision"], "quarter")
        accounts["hold"]["net_eur"] = 99
        self.assertEqual(price(accounts, .02, 0, .0001)["decision"], "hold")

    def test_no_tie_break_under_floor(self):
        accounts = dict(hold=dict(net_eur=100), quarter=dict(net_eur=100.00001))
        self.assertIsNone(price(accounts, 0, 0, .0001)["decision"])
        with self.assertRaises(ValueError):
            price(accounts, 0, 105, .0001)


if __name__ == "__main__":
    unittest.main()
