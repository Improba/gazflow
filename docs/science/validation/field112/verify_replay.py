"""Offline corruption tests on a local replay. Originals are never modified."""

import hashlib
import sys
import tempfile
import unittest
from pathlib import Path

import check
import prepare


class ReplayTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        for name in ("inputs.txt", "observations.txt", "predictions.txt"):
            (self.folder / name).write_bytes((REPLAY / name).read_bytes())
        self.assertEqual(len(list(check.profiles(self.folder))), 26)

    def test_manifest(self):
        digest = hashlib.sha256(prepare.MANIFEST.read_bytes()).hexdigest()
        self.assertEqual(digest, "861a14b50b31c11c999fcc5eee32da49370fe4193a620aebaa4b51719f177990")

    def test_source(self):
        name = prepare.MANIFEST.read_text().split()[1]
        (self.folder / name).write_bytes(b"corrupted")
        with self.assertRaisesRegex(ValueError, "source fingerprint mismatch"):
            prepare.tables(self.folder)

    def test_fingerprints(self):
        for name in ("inputs.txt", "observations.txt"):
            with self.subTest(name=name):
                path = self.folder / name
                original = path.read_bytes()
                path.write_bytes(original + b"\n")
                with self.assertRaisesRegex(ValueError, name):
                    list(check.profiles(self.folder))
                path.write_bytes(original)

    def test_prediction(self):
        path = self.folder / "predictions.txt"
        rows = path.read_text().splitlines()
        for column, value, reason in ((1, "100", "Expected"), (2, "nan", "Colebrook"),
                                      (3, "1234", "Hofer")):
            with self.subTest(column=column):
                fields = rows[1].split()
                fields[column] = value
                path.write_text("\n".join([rows[0], " ".join(fields), *rows[2:]]))
                with self.assertRaisesRegex(ValueError, reason):
                    list(check.profiles(self.folder))
        path.write_text("\n".join(rows[:-1]))
        with self.assertRaisesRegex(ValueError, "78 predictions"):
            list(check.profiles(self.folder))


if __name__ == "__main__":
    REPLAY = Path(sys.argv.pop(1))
    unittest.main()
