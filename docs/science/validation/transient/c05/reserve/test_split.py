"""Refuse a reused first reserve run or an off-grid or incomplete proof."""
import json
import unittest

import audit_reserve as old
import audit_split as split


class Split(unittest.TestCase):
    def proof(self):
        rows = [dict(step=i, t_s=i, detailed=True) for i in range(1,323)]
        rows += [dict(step=i, t_s=t, detailed=True) for i,t in [(323,81150),(324,81225)]]
        events = [("C05S-BEGIN", split.HEADER)] + [("C05S", r) for r in rows]
        events.append(("C05S-END", {"retained":26}))
        return split.LIBTEST + b"\n".join(tag.encode()+b" "+json.dumps(row).encode()
                                           for tag,row in events)

    def test_strict_separation(self):
        proof = self.proof()
        self.assertEqual(len(split.read_split(proof)[0]), 324)
        with self.assertRaises(ValueError):
            old.read_reserve(proof)
        for mistake in (proof.replace(b"C05S", b"C05R"),
                        proof.replace(split.SHA.encode(), old.SHA.encode()),
                        proof.replace(b'"retained": 26', b'"retained": 24')):
            with self.assertRaises(ValueError):
                split.read_split(mistake)

    def test_endpoints(self):
        proof = self.proof()
        for mistake in (proof.replace(b'"t_s": 81150', b'"t_s": 81300'),
                        proof.replace(b'"t_s": 81225', b'"t_s": 81225.0000001'),
                        proof.replace(b'"detailed": true', b'"detailed": false'),
                        proof.replace(b'"step": 324', b'"step": 325')):
            with self.assertRaises(ValueError):
                split.read_split(mistake)

    def test_last_row_is_still_checked(self):
        rows,_ = split.read_split(self.proof())
        for at in (0, 321, 322, 323):
            reference = [dict(r, cumulative_kg=0.) for r in rows]
            altered = [r.copy() for r in reference]
            altered[at]["cumulative_kg"] = 1e-19
            with self.assertRaises(ValueError):
                old.prefix(reference, altered)


if __name__ == "__main__":
    unittest.main()
