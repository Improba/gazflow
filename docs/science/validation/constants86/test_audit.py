"""Source inventory controls independent of the current list of values."""

from pathlib import Path
import tempfile
import unittest

from audit import compare, declarations, inventory, main


class Review(unittest.TestCase):
    def test_inventory(self):
        main()

    def test_multiline_constants_and_defaults(self):
        with tempfile.TemporaryDirectory() as folder:
            p = Path(folder) / "control.rs"
            p.write_text("""pub(crate) const ORDER: u8 = 2;
const SAFETY: f64 =
    1e-2;
impl Default for StepControl {
    fn default() -> Self {
        Self {
            min_seconds: 0.1,
            mode: Mode::default(),
        }
    }
}
""")
            self.assertEqual(list(declarations(p.parent)), [
                ("control.rs", "ORDER", "u8", "2"),
                ("control.rs", "SAFETY", "f64", "1e-2"),
                ("control.rs", "StepControl.min_seconds", "default", "0.1"),
            ])

    def test_inventory_diff(self):
        entries = list(inventory("| `x.rs` | `MAX` | `f64` | `1.0` |"))
        self.assertEqual(entries, [("x.rs", "MAX", "f64", "1.0")])
        self.assertFalse(compare(entries, entries))
        for changed in [[], entries * 2, [("x.rs", "MAX", "f64", "1.1")]]:
            self.assertTrue(compare(entries, changed))
