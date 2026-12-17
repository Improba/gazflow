"""Refuse local or shared overflows, a changed prefix and hidden material losses."""
import unittest

from audit_reserve import check_columns, prefix, ledger


class Reserve(unittest.TestCase):
    def row(self):
        return dict(columns={"1": 3536, "384": 1}, parcels=3920, max_per_pipe=384,
                    extra={"pipe_1213": 384}, tracked=384, tracked_kg=10.)

    def test_exact_capacity(self):
        self.assertEqual(check_columns(self.row()), 128)
        for changes in [
            dict(columns={"1": 3535, "384": 1}, parcels=3919),
            dict(columns={"1": 3536, "385": 1}, max_per_pipe=385, parcels=3921,
                 extra={"pipe_1213": 385}, tracked=385),
            dict(columns={"1": 3535, "257": 1, "384": 1}, parcels=4176,
                 extra={"pipe_1213": 384, "pipe_1214": 257}),
            dict(columns={"3": 3536, "384": 1}, parcels=10992),
            dict(extra={}), dict(tracked=256), dict(tracked_kg=0.), dict(parcels=3921),
        ]:
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                check_columns(dict(self.row(), **changes))

    def test_prefix(self):
        a = dict(t_s=300, step=1, elapsed_s=1., rss_peak_kib=1, worst_pa=-1., linepack_kg=10.)
        b = dict(a, elapsed_s=3., rss_peak_kib=4, columns={})
        self.assertEqual(prefix([a], [b]), 1)
        for bad in [[], [dict(b, worst_pa=0.)], [dict(b, linepack_kg=11.)]]:
            with self.assertRaises(ValueError):
                prefix([a], bad)

    def test_material_ledger(self):
        self.assertEqual(ledger((4., 7., 6., 2., 1.)), 0.)
        for bad in [(4., 7., 6., 2., 0.), (4., 7., 6., 4., -1.), (4., 7., 6., 2., float("nan"))]:
            with self.assertRaises(ValueError):
                ledger(bad)

    def test_candidate_cannot_be_a_relabelled_control(self):
        import json
        from audit_reserve import BASE, LIBTEST, SHA, SPEC, read_reserve
        start = dict(inputs=BASE.INPUTS, policy=SPEC["policy"], protocol_sha256=SHA)
        data = LIBTEST + b"C05R-BEGIN " + json.dumps(start).encode() + b'\nC05R {"step":1}\n'
        self.assertEqual(read_reserve(data), ([{"step": 1}], None))
        for bad in (data.replace(b"384", b"256"), data + data, data.replace(b"C05R", b"C05"),
                    data.replace(b"0.01", b"0.02"), data + b"C05R-END {"):
            with self.assertRaises(ValueError):
                read_reserve(bad)

    def test_continuity_of_each_component_even_for_equal_total_mass(self):
        from audit_reserve import material
        parts = [2., 4.] + [0.]*19
        balance = {}
        for op in ("initial", "final", "injected", "withdrawn", "fuel"):
            stock = op in ("initial", "final")
            balance[op+"_mass_kg"] = 1. if stock else 0.
            balance[op+"_moles"] = parts if stock else [0.]*21
        row = dict(balance=balance, stored_kg=1., tracked_kg=.3, linepack_kg=1.)
        self.assertEqual(material([row, row])["max_step_component_mol"], 0.)
        shifted = [3., 3.] + [0.]*19
        wrong = dict(row, balance=dict(balance, initial_moles=shifted, final_moles=shifted))
        with self.assertRaises(ValueError):
            material([row, wrong])
