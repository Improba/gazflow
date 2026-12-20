import json
from pathlib import Path
import unittest
from zipfile import ZipInfo

import audit as a


class MetadataTest(unittest.TestCase):
    def test_denies_all_tabular_payloads_before_opening(self):
        class NoReads:
            def read(self, member):
                raise AssertionError(f"Lecture inattendue: {member}")

        for case in a.CASES:
            for kind in ("csv", "parquet"):
                path = f"{a.ROOT}anomalous-scenarios/{kind}/anom_gestdown/constant_segment/{case}.{kind}"
                with self.assertRaisesRegex(ValueError, "exclue"):
                    a.read_metadata(NoReads(), path)

    def test_inventory_rejects_missing_or_ambiguous_paths(self):
        name = f"{a.ROOT}anomalous-scenarios/csv/anom_gestdown/constant_segment/leakG3.csv"
        entry = ZipInfo(name)
        entry.CRC = 0
        with self.assertRaisesRegex(ValueError, "manquant"):
            a.catalogue([entry])
        with self.assertRaisesRegex(ValueError, "répétés"):
            a.catalogue([entry, entry])

    def test_general_readme_metadata_is_kept_distinct(self):
        rows = "G3 | Leak 1 | Strong | 4000s | Steady State\nC1 | Compressor Start Delay | Strong | 1000s | Initial Ramp-up"
        parsed = a.declared_scenarios(rows)
        self.assertEqual(parsed["leakG3"]["general_time"], "4000s")
        self.assertEqual(parsed["startdelayC1"]["general_phase"], "Initial Ramp-up")
        with self.assertRaisesRegex(ValueError, "incomplètes"):
            a.declared_scenarios(rows.splitlines()[0])

    def test_saved_provenance_keeps_command_gaps_visible(self):
        proof = json.loads(Path(__file__).with_name("provenance.json").read_bytes())
        normal, anomalous = (proof["models"][kind] for kind in ("nominal", "anomalous"))
        self.assertEqual(normal["c1_ramp_241"], anomalous["c1_ramp_241"])
        self.assertEqual(anomalous["g3_step_541"]["step_time"], "1")
        self.assertEqual(anomalous["channels"], normal["channels"])
        self.assertEqual(proof["scripts"]["target_case_references"], dict.fromkeys(a.CASES, []))
        self.assertTrue(all(len(item) == 4 for item in proof["inventory"].values()))
