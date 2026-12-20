import unittest

from repeat_hourly import pairs, summarize


class Pairs(unittest.TestCase):
    def setUp(self):
        self.hashes = {"default": "d" * 64, "embedded": "e" * 64}
        self.rows = [dict(pair=i, arm=name, wall=10, ms=i if i else 9000,
                          sha256=self.hashes[name], balance=1e-5) for i, name in pairs()]

    def test_alternation_and_warmup(self):
        self.assertEqual(list(pairs())[:4], [(0, "embedded"), (0, "default"), (1, "default"), (1, "embedded")])
        result = summarize(self.rows, self.hashes)
        self.assertEqual(result["default"]["ms"], dict(median=10.5, p95=19, maximum=20, below=20))
        self.assertEqual(result["embedded"]["wall"]["below"], 0)

    def test_missing_or_changed(self):
        with self.assertRaises(ValueError):
            summarize(self.rows[:-1], self.hashes)
        for key, value in (("sha256", "0" * 64), ("wall", 0), ("ms", 20000), ("balance", -.002), ("pair", 2)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                summarize([dict(self.rows[0], **{key: value})] + self.rows[1:], self.hashes)
