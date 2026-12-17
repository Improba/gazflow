"""Deny an incomplete day, altered duties, missing fuel and inventory depletion."""
import unittest

from audit_day import check_totals, delta, require_coverage


class Witness(unittest.TestCase):
    def test_exact_extrema_and_zero_area(self):
        self.assertEqual([delta(i * 3600) for i in [0, 3, 6, 9, 12, 24]], [0, 1, 0, -1, 0, 0])
        self.assertAlmostEqual(sum(delta(i * 300) for i in range(1, 289)), 0.0)

    def test_missing_or_duplicate_step(self):
        stamps = [i * 300 for i in range(1, 289)]
        require_coverage(stamps)
        for wrong in [stamps[:-1], [300] + stamps[1:2] + stamps[1:], stamps[:3]+[1199]+stamps[4:]]:
            with self.assertRaises(ValueError):
                require_coverage(wrong)

    def test_cannot_credit_fuel_as_delivery_or_deplete_stock(self):
        check_totals(120, 100, 20, 0, 100)
        for wrong in [(120, 100, 0, 0, 100), (118, 100, 20, -2, 100), (120, 100, 20, 0, 110)]:
            with self.assertRaises(ValueError):
                check_totals(*wrong)

    def test_false_equilibrium_and_excess_residuals_are_rejected(self):
        from audit_day import initial_ok
        solver = {"relative_tolerance": 1e-8, "continuity_tolerance": 1e-12}
        report = {"scaled_residual": 0., "relative_mass_imbalance": 0.}
        eq = {"is_equilibrium": True, "report": report, "max_relative_pressure_mismatch": 0.,
              "max_relative_density_mismatch": 0.}
        self.assertTrue(initial_ok(eq, solver))
        self.assertFalse(initial_ok(dict(eq, is_equilibrium=False), solver))
        self.assertFalse(initial_ok(dict(eq, report=dict(report, scaled_residual=1e-7)), solver))
        self.assertFalse(initial_ok(dict(eq, report=dict(report, relative_mass_imbalance=1e-11)), solver))
        self.assertFalse(initial_ok(dict(eq, max_relative_pressure_mismatch=1e-7), solver))

    def test_density_at_both_ends(self):
        from audit_day import inventory
        a = dict(pressure_pa_abs=110., mass_flow_kg_s=1., density_kg_m3=2.)
        b = dict(pressure_pa_abs=100., mass_flow_kg_s=1., density_kg_m3=4.)
        import xml.etree.ElementTree as ET
        edge = ET.fromstring('<pipe from="a" to="b"><flowMin value="-10"/><flowMax value="10"/></pipe>')
        keys = range(278)
        states = dict.fromkeys(keys, [a, b])
        args = states, dict.fromkeys(keys, 5.), {"a": 110., "b": 100.}, dict.fromkeys(keys, 1.), dict.fromkeys(keys, edge)
        self.assertEqual(inventory(*args, initial=True), dict.fromkeys(keys, 15.))
        b["mass_flow_kg_s"] = 0.5
        with self.assertRaises(ValueError):
            inventory(*args, initial=True)
        b["density_kg_m3"] = -1.
        with self.assertRaises(ValueError):
            inventory(*args)

    def test_nomination_xml_and_daily_margin_cutoff(self):
        import math
        import xml.etree.ElementTree as ET
        from audit_day import base, critical_nomination
        node = ET.fromstring(
            '<node id="sink" type="exit"><flow value="0"/>'
            '<pressure bound="lower" value="1" unit="bar"/>'
            '<contractPressureMax bound="upper" value="2" unit="barg"/></node>'
        )
        for boundary, direction in [(100000., 1), (301325., -1)]:
            edge = boundary - direction
            self.assertEqual(base.XML["signed_nomination"](node, edge), 0.)
            beyond = math.nextafter(edge, -direction * math.inf)
            with self.assertRaisesRegex(ValueError, "nominated pressure"):
                base.XML["signed_nomination"](node, beyond)
        ok = dict(margin_pa=10., node="a", t=300)
        critical = dict(margin_pa=-1., node="b", t=600)
        self.assertEqual(critical_nomination([ok, critical]), critical)
        for margin in [math.nextafter(-1., -math.inf), -2., float("nan"), math.inf]:
            with self.subTest(margin=margin), self.assertRaisesRegex(ValueError, "nominated pressure"):
                critical_nomination([ok, dict(critical, margin_pa=margin)])
