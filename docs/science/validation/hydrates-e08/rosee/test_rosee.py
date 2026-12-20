"""Contrôles numériques, refus et relecture optionnelle des données NIST."""

import json
from math import exp, fsum
import os
from pathlib import Path
import tempfile
import unittest

import confrontation as c
from rosee import LiquidDew, content, fraction, cp

HERE = Path(__file__).resolve().parent


def gas_fugacity(t, y, density):
    # Ajouter h mol d'eau à 1 mol de mélange à volume et température constants.
    gas = cp.AbstractState("HEOS", "Methane&Water")
    gas.specify_phase(cp.iphase_gas)

    def energy(h):
        gas.set_mole_fractions([(1 - y) / (1 + h), (y + h) / (1 + h)])
        gas.update(cp.DmolarT_INPUTS, (1 + h) * density, t)
        return (1 + h) * gas.alphar()

    h = 1e-6
    derivative = (energy(h) - energy(-h)) / (2 * h)
    return y * density * gas.gas_constant() * t * exp(derivative)


def liquid_fugacity(p, t):
    # Départ sur la branche vapeur saturée, intégration du volume molaire liquide.
    water = cp.AbstractState("HEOS", "Water")
    water.update(cp.QT_INPUTS, 1, t)
    psat, fsat = water.p(), water.fugacity(0)
    water.specify_phase(cp.iphase_liquid)
    h = (p - psat) / 32

    def volume(i):
        water.update(cp.PT_INPUTS, psat + i * h, t)
        return 1 / water.rhomolar()

    middle = fsum((4 if i % 2 else 2) * volume(i) for i in range(1, 32))
    integral = h / 3 * (volume(0) + middle + volume(32))
    return fsat * exp(integral / (t * water.gas_constant()))


class DewTests(unittest.TestCase):
    def test_units(self):
        # Une mole d'eau pour mille moles de méthane sec.
        self.assertAlmostEqual(content(1 / 1001), 18.0153 / .02241396954, places=4)
        for y in [.00022, .001, .004]:
            self.assertAlmostEqual(fraction(content(y)), y, places=14)

    def test_domain(self):
        model = LiquidDew()
        for p, w in [(5e6, None), (0, 100), (5e6, 0), (5e6, -1), (6e6, 5000),
                     (5e6, float("nan")), (float("inf"), 200), (24e6, 200)]:
            with self.assertRaises(ValueError):
                model.temperature(p, w)
        self.assertIsNone(model.temperature(4e6, content(.00011)))

    def test_fugacities(self):
        model = LiquidDew()
        for p, y in [(5e6, .00029), (19e6, .00037), (5e6, .004)]:
            t = model.temperature(p, content(y))
            vapor = gas_fugacity(t, y, model.vapor.rhomolar())
            liquid = liquid_fugacity(p, t)
            self.assertAlmostEqual(vapor / liquid, 1, delta=1e-7)

    def test_refuse_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "je400684k.json").write_text("{}")
            with self.assertRaisesRegex(ValueError, "empreinte"):
                c.source(Path(tmp), c.FROST)

    def test_unique_keys(self):
        row = dict(VariableValue=[dict(nVarNumber=i, nVarValue=i) for i in (1, 2)],
                   PropertyValue=[dict(nPropValue=1, CombinedUncertainty=dict(
                       nCombExpandUncertValue=.1))])
        with self.assertRaisesRegex(ValueError, "doublon"):
            c.keyed([row, row], dict(T=1, x=2))

    @unittest.skipUnless(os.getenv("ROSEE"), "archives ThermoML externes")
    def test_replay(self):
        report = c.calculate(Path(os.environ["ROSEE"]))
        self.assertEqual(report, json.loads((HERE / "confrontation.json").read_bytes()))
        self.assertEqual(report["frost_unmatched_gas_rows"], [22])
        self.assertEqual(report["frost"]["count"], 22)
        self.assertEqual(report["fonseca"]["count"], 6)
        self.assertGreater(report["fonseca"]["maximum_abs_k"], 13)


if __name__ == "__main__":
    unittest.main()
