"""Cross-check energy arithmetic directly in GJ using the source units."""
from dataclasses import replace
from decimal import Decimal as D
import json
import os
from pathlib import Path
import tempfile
import unittest

from foothills import Day, HERE, archive, audit, comptage, gj, read_pdf, report


class Foothills(unittest.TestCase):
    def test_energy_column_not_an_input(self):
        day = Day(D("36"), D("1"), D("36"))
        altered = replace(day, energy_gj=D("100"))
        self.assertEqual(archive([day], "dated"), archive([altered], "dated"))
        self.assertEqual(audit([day], "dated")["total_gj"], D("36"))
        self.assertEqual(audit([altered], "dated")["outside_rounding_days"], [1])

    def test_incompatible_temperature(self):
        data = archive([Day(D("36"), D("1"), D("36"))], "dated")
        data["intervals"][0]["pcs_basis"]["combustion_temperature"] = "c25"
        with self.assertRaises(comptage.CountingError):
            comptage.reconstruct(data)

    def test_invalid_archive(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "tc.pdf"
            path.write_bytes(b"not a report")
            with self.assertRaises(ValueError):
                read_pdf(path)

    @unittest.skipUnless(os.getenv("E04_PDF"), "external TC Energy report")
    def test_public_report(self):
        path = Path(os.environ["E04_PDF"])
        days = read_pdf(path)
        result = report(path)
        self.assertEqual(json.loads(json.dumps(result, default=str)),
                         json.loads((HERE / "comparaison.json").read_text()))
        daily = comptage.reconstruct(archive(days, "dated"))["intervals"]
        for day, line in zip(days, daily, strict=True):
            for sign, field in [(-1, "lower"), (0, "value"), (1, "upper")]:
                energy = ((day.volume_e3m3 + sign * D("0.05"))
                          * (day.pcs_mj_m3 + sign * D("0.005")))
                self.assertEqual(gj(line["gross_energy_kwh"], field), energy)
        dated, rotate, gap, carry = (result["scenarios"][s]
                                      for s in ("dated", "rotate", "gap", "carry"))
        self.assertEqual(dated["outside_rounding_days"], [])
        self.assertLess(abs(rotate["total_delta_gj"]), abs(dated["total_delta_gj"]))
        self.assertEqual(len(rotate["outside_rounding_days"]), 15)
        self.assertEqual((gap["volume_days"], gap["energy_days"]), (16, 15))
        self.assertIsNone(gap["total_gj"])
        paired = [d for i, d in enumerate(days, 1) if i != 15]
        mean = (sum(d.volume_e3m3 * d.pcs_mj_m3 for d in paired)
                / sum(d.volume_e3m3 for d in paired))
        self.assertEqual(gap["paired_pcs_mj_m3"], mean.quantize(D(".000001")))
        self.assertEqual(carry["substituted_days"], [15])
        self.assertIsNone(carry["lower_gj"])
        self.assertIsNone(carry["upper_gj"])
        self.assertEqual(carry["total_gj"] - dated["total_gj"], D("2864.19"))


if __name__ == "__main__":
    unittest.main()
