import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

from evaluate import balance_score, evaluate, score
from predict import chronicle, estimate, fit_model, quantile
from prepare import NS, project_fixture, verify_run


class ProtocolTests(unittest.TestCase):
    def test_primary_fit_uses_only_peer_history(self):
        rows = [
            [float(i), float(i % 5), float(i % 7), 3.0 - 0.1 * i]
            for i in range(24)
        ] + [[float(i), 0.0, 0.0] for i in range(24, 30)]
        fixture = {"development_rows": 24, "fit_rows": 14, "rows": rows, "source_sha256": "public"}
        with patch.multiple("predict", N=30, DEV=24, FIT=14, SOURCE_HASH="public"):
            predicted = chronicle(fixture)
            self.assertEqual(predicted["first_rank"], 25)
            self.assertEqual(len(predicted["models"]["dynamic"]["predictions"]), 6)
            changed_future = json.loads(json.dumps(fixture))
            changed_future["rows"][-1][0] += 999.0
            changed_prediction = chronicle(changed_future)
            for name in ("static", "dynamic"):
                self.assertEqual(predicted["models"][name]["fit"], changed_prediction["models"][name]["fit"])
                self.assertEqual(
                    predicted["models"][name]["predictions"][:-1], changed_prediction["models"][name]["predictions"][:-1]
                )
            rows[-1].append(99.0)
            with self.assertRaisesRegex(ValueError, "cible réservée"):
                chronicle(fixture)

    def test_projection_skips_reserved_target_and_source(self):
        def make_row(rank, replacement):
            values = [str(n) for n in range(1, 8)]
            if rank > 3:
                values[0:2] = replacement
            cells = "".join(f'<c r="{letter}{rank}"><v>{v}</v></c>' for letter, v in zip("ABCDEFG", values, strict=True))
            return f'<row r="{rank}">{cells}</row>'

        with TemporaryDirectory(dir=".") as temporary:
            path = Path(temporary) / "fixture.xlsx"
            def write_book(replacement):
                rows = "".join(make_row(i, replacement) for i in range(1, 6))
                with ZipFile(path, "w") as archive:
                    archive.writestr("xl/worksheets/sheet1.xml", f'<worksheet xmlns="{NS[1:-1]}"><sheetData>{rows}</sheetData></worksheet>')
            with patch.multiple("prepare", N=4, DEV=2, FIT=1):
                write_book(["1", "2"])
                original = project_fixture(path)
                write_book(["undefined address", "unreadable reserved truth"])
                self.assertEqual(original, project_fixture(path))
                self.assertEqual(original["rows"], [[5.0, 6.0, 7.0, 2.0]] * 2 + [[5.0, 6.0, 7.0]] * 2)

    def test_interval_and_linear_solution(self):
        self.assertEqual(quantile(range(1, 11), 0.90, extra=1), 10)
        fitted = fit_model([[float(x)] for x in range(10)], [2 * x + 1 for x in range(10)])
        self.assertAlmostEqual(estimate([5], fitted)[0], 10 + 1 / 1.001)
        self.assertTrue(estimate([10], fitted)[1])
        self.assertEqual(score([0, 1, 2], [0, 0, 0], width=1)["covered"], 2)
        self.assertEqual(balance_score([-0.01, 0.0, 0.1])["abs_le_0_01"], 2 / 3)

    def test_seal_rejects_modified_file(self):
        with TemporaryDirectory(dir=".") as temporary:
            path = Path(temporary)
            (path / "predictions.json").write_text("{}")
            with self.assertRaisesRegex(ValueError, "Empreinte invalide"):
                verify_run(path, {"predictions.json": "modified"})


if __name__ == "__main__":
    unittest.main()
