"""Simuler une erreur Zenodo sans accès aux services publics."""
from collections import Counter
from http.server import BaseHTTPRequestHandler, HTTPServer
from io import BytesIO
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread
import unittest
from zipfile import ZipFile
from gaslib39 import extract, historical


class TestDownloads(unittest.TestCase):
    def test_changed_archive_is_refused_before_writing(self):
        with TemporaryDirectory() as work:
            folder = Path(work)
            archive = folder / "test.zip"
            archive.write_bytes(b"unexpected response")
            with self.assertRaisesRegex(ValueError, "Empreinte"):
                extract(archive, folder / "target")
            self.assertFalse((folder / "target").exists())

    def test_historical_serialization_preserves_flow_value(self):
        name, raw = historical("GasLibE-39-v1-20260831_01.scn",
                               b'<scenario id="GasLibE_39_scenario_01"><flow value="12.345" '
                               b'unit="1000m_cube_per_hour"/></scenario>')
        self.assertEqual(name, "GasLib-39-v1-20231119_01.scn")
        self.assertEqual(raw, b'<scenario id="GasLib_39_scenario_01"><flow value="12.345"/></scenario>\n')

    def test_retry_and_keep_previous_corpus(self):
        requests = Counter()
        archive = BytesIO()
        with ZipFile(archive, "w") as data:
            data.writestr("network.net", "new")

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                requests[self.path] += 1
                status = 200
                if self.path.endswith("IGGIELGN.zip"):
                    status = {1: 504, 2: 200}.get(requests[self.path], 404)
                self.send_response(status)
                self.end_headers()
                self.wfile.write(archive.getvalue() if status == 200 else b"error")

            def log_message(self, *args):
                pass

        with TemporaryDirectory() as work, HTTPServer(("127.0.0.1", 0), Handler) as server:
            thread = Thread(target=server.serve_forever, daemon=True)
            thread.start()
            directory = Path(work) / "scripts"
            directory.mkdir()
            script = directory / "fetch_test_corpus.sh"
            source = Path(__file__).with_name(script.name).read_text()
            script.write_text(re.sub(r"https://[^/]+/", f"http://127.0.0.1:{server.server_port}/", source))
            # Isoler la reprise HTTP du contrôle des deux véritables archives.
            (directory / "gaslib39.py").write_text(
                "from zipfile import ZipFile\nimport sys\nZipFile(sys.argv[1]).extractall(sys.argv[2])\n")
            (directory / "extract_scigrid_snippet.py").write_text(
                "from pathlib import Path\nimport sys\n(Path(sys.argv[2]) / 'snippet').touch()\n")
            corpus = directory.parent / "docs/testing/corpus/external"
            network = corpus / "gaslib-39/network.net"
            try:
                subprocess.run(["bash", script], check=True, capture_output=True, timeout=15)
                self.assertEqual(len(requests), 4)
                self.assertEqual(sum(requests.values()), 5)
                self.assertEqual(network.read_text(), "new")
                self.assertTrue((corpus / "scigrid/fr-snippet/snippet").is_file())
                network.write_text("previous")
                bad = subprocess.run(["bash", script], capture_output=True, timeout=15)
                self.assertNotEqual(bad.returncode, 0)
                self.assertEqual(sum(requests.values()), 9)
                self.assertEqual(network.read_text(), "previous")
                self.assertFalse(list(corpus.glob(".fetch.*")))
            finally:
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    unittest.main()
