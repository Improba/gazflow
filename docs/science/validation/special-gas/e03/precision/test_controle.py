import unittest

import controle as c


class Audit(unittest.TestCase):
    def test_numeric_identity_units_and_denominator(self):
        self.assertEqual(c.mpa_pa("16.7432"), 16_743_200)
        self.assertAlmostEqual(c.expanded(14.,.031),.00434)
        self.assertAlmostEqual(c.leachman_error(1.),-100/101)
        self.assertTrue(c.outside(11.001,10.,10.))
        self.assertFalse(c.outside(11.,10.,10.))

    def test_missing_state_or_wrong_source_refused(self):
        article = c.ARTICLE.read_text()
        rows = c.table6(article)
        self.assertEqual(sum(r[0]=="2026" for r in rows),101)
        with self.assertRaises(ValueError):
            c.table6(article.replace('id="Tab6"','id="lost"'))
        with self.assertRaises(ValueError):
            c.table6(article.replace("2024 data with new sinker calibration","other"))
        with self.assertRaises(ValueError):
            c.check_csv(rows, c.CSV.read_text().replace("18.8029","18.8020",1))

    def test_independent_curve_and_reproduction(self):
        eq = c.read_equation(c.default_crate())
        value = eq(300.,1e7)
        self.assertTrue(7 < value < 8.5)
        with self.assertRaises(ValueError):
            eq(300.,1e9)
        report = c.audit(eq)
        self.assertEqual([x["outside_U"] for x in report["campaigns"]],[14,11,3])
        self.assertEqual(len(report["observations"]),151)
        self.assertTrue(all(x["phase"]=="supercritical" for x in report["observations"]))
        self.assertEqual(report["summary"]["outside_all_display_corners"],9)
        self.assertEqual(report["summary"]["leachman_display_sensitive_ids"],[58,94])
        self.assertEqual(report["summary"]["threshold_failures"],0)

    def test_inconsistent_log_refused(self):
        with self.assertRaises(ValueError):
            c.confirm("sample",dict(n=5,bias=0.,p95=0.,max=0.,outside_U=2),
                      "E03 sample n=5 bias=0.000000000 p95=0.000000000 max=0.000000000 outside_U=1")
