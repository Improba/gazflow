"""Profile coverage must not be inferred from just the available samples."""
from hashlib import sha256
import json
import os
from pathlib import Path
import unittest

import equilibrium as eq
from pipe_profile import parse, profile


class Profiles(unittest.TestCase):
    def setUp(self):
        self.raw = (eq.DOCS.parents[2] / "contracts/study-v1/nominal/network.json").read_bytes()
        self.obs = json.loads((eq.DOCS / "profil-entree.json").read_bytes())
        self.rows = self.obs["pipes"]["pipe"]
        self.model = eq.Model(tuple(eq.Point(i, i * 1e6, 1000, 270 + 2 * i, .01)
                                    for i in range(2, 9)), ())

    def run_profile(self):
        return profile(self.raw, json.dumps(self.obs).encode(), self.model)

    def test_exact_coverage(self):
        rows = self.run_profile()["pipes"][0]["segments"]
        self.assertEqual([x["from_m"] for x in rows], [0, 4000, 8000, 12000, 15000, 17000])
        self.assertEqual(rows[-1]["to_m"], 20000)
        self.assertEqual(rows[-2]["reason"], "missing_humidity")
        self.assertEqual(rows[-1]["reason"], "missing_state")

    def test_omitted_pipe_stays_visible(self):
        net = json.loads(self.raw)
        net["edges"].append(dict(net["edges"][0], id="parallel"))
        self.raw = json.dumps(net).encode()
        self.obs["network_sha256"] = sha256(self.raw).hexdigest()
        pipe = self.run_profile()["pipes"][1]
        self.assertEqual(pipe["id"], "parallel")
        self.assertEqual(pipe["segments"][0]["reason"], "missing_state")
        self.assertIsNone(pipe["segments"][0]["temperature_k"])

    def test_invalid_span(self):
        for end in (17000, 16000, 19999, 20001, True, 1e999):
            self.rows[-1]["to_m"] = end
            with self.assertRaises(ValueError):
                self.run_profile()

    def test_unreliable_inputs(self):
        for k, v in (("time_utc", "2026-02-29T12:00:00Z"), ("time_utc", "2026-01-15T12:00"),
                     ("pipes", {"other": self.rows}), ("network_sha256", "0" * 64),
                     ("pipes", {"pipe": self.rows * 200}), ("study", " ")):
            previous = self.obs[k]
            self.obs[k] = v
            with self.assertRaises(ValueError):
                self.run_profile()
            self.obs[k] = previous
        with self.assertRaises(ValueError):
            parse(b'{"pipe":null,"pipe":0}')
        self.rows[0]["state"]["pressure_pa_abs"] = -1
        with self.assertRaises(ValueError):
            self.run_profile()

    def test_sealed_example(self):
        cache = Path(os.environ.get("E08_CACHE", eq.CACHE))
        if not cache.is_dir():
            self.skipTest("local NIST cache not installed")
        model, _ = eq.load(cache)
        observed = profile(self.raw, (eq.DOCS / "profil-entree.json").read_bytes(), model)
        self.assertEqual(observed, json.loads((eq.DOCS / "profil.json").read_bytes()))


if __name__ == "__main__":
    unittest.main()
