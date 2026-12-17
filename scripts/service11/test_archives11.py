import hashlib
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from zipfile import ZipFile

import os

from archives11 import NETWORK, PACK_SHA, SCHEMA, index


PACK = Path(os.environ.get("GAZFLOW_B14_FILE", "service11.b14"))


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def encode(body):
    return json.dumps(body).encode()


def fixture(folder):
    pack = json.loads(PACK.read_bytes())
    times = list(range(300, 86401, 300))
    lines, keys = [], []
    for study in pack["studies"]:
        variant = study["variant"]
        run = f"original-{variant}"
        calendar = {"accepted_times_s": times, "status": "converged"}
        pieces = {
            "network.json": encode({}),
            "scenario.json": encode({"variant": variant, "request": {"boundary_profiles": study["boundary_profiles"]}}),
            "engine.json": encode({}),
            "calendar.json": encode(calendar),
            "publication.json": encode({"times_s": times}),
        }
        manifest = {"schema_version": "gazflow-study/v1", "sha256": {name: digest(raw) for name, raw in pieces.items()}}
        path = folder / "test.zip"
        with ZipFile(path, "w") as archive:
            for name, raw in pieces.items():
                archive.writestr(name, raw)
            archive.writestr("manifest.json", encode(manifest))
        zip_hash = digest(path.read_bytes())
        path.rename(folder / f"{zip_hash}.zip")
        report = encode({"kind": "transient", "network_id": NETWORK, "result": {
            "run_id": run, "status": "converged",
            "model_stamp": {"network_sha256": study["network_sha256"]},
            "last_accepted_time_s": times[-1], "accepted_step_count": len(times),
            "accepted_steps": [{"time_s": time} for time in times],
        }})
        report_hash = digest(report)
        (folder / f"{report_hash}.json").write_bytes(report)
        row = dict(network=NETWORK, variant=variant, run=run, zip_sha256=zip_hash)
        lines.append(json.dumps(dict(**row, file_sha256=PACK_SHA, schema_version=SCHEMA,
                                     candidate_id=study["candidate_id"], network_sha256=study["network_sha256"],
                                     status="converged", terminal_matches=True, equilibrium=True, time_s=86400,
                                     steps=len(times), replayId=f"replay-{variant}", coldId=f"cold-{variant}")))
        lines.append("F1-EXPORT " + json.dumps(dict(**row, export_sha256=report_hash)))
        keys.append(zip_hash)
    lines.append("F1-COMPLETE " + PACK_SHA)
    log = folder / "test.log"
    log.write_text("\n".join(lines), encoding="utf-8")
    return log, keys, lines


@unittest.skipUnless(PACK.is_file(), "Fichier de consignes B14-SERVICE requis")
class ProofTest(unittest.TestCase):
    def test_completeness_and_rejection_of_an_omitted_export(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            log, keys, lines = fixture(folder)
            self.assertEqual(index(PACK, log, folder),
                             [f"{key} {variant} 11 0" for key, variant in zip(keys, ("nominal", "peak", "outage"))])
            log.write_text("\n".join(lines[:3] + lines[4:]), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Exports JSON"):
                index(PACK, log, folder)

    def test_refuses_a_replaced_archive(self):
        with TemporaryDirectory() as tmp:
            folder = Path(tmp)
            log, keys, _ = fixture(folder)
            (folder / f"{keys[1]}.zip").write_bytes(b"autre dossier")
            with self.assertRaisesRegex(ValueError, "ZIP peak : empreinte différente"):
                index(PACK, log, folder)


if __name__ == "__main__":
    unittest.main()
