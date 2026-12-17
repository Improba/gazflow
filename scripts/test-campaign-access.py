"""Authenticated campaign requests must keep credentials on the intended service."""
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import patch
from urllib.error import HTTPError

client = runpy.run_path(str(Path(__file__).with_name("gazflow-campaign.py")))


class Access(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.token = Path(self.directory.name) / "key"
        self.token.write_text("a" * 43 + "\n")

    def test_no_environment_proxy_for_local_tokens(self):
        from urllib.request import ProxyHandler
        with patch.dict("os.environ", {"http_proxy": "http://proxy.invalid:8818"}, clear=True):
            for host in ("127.0.0.1", "localhost", "[::1]"):
                api = client["CampaignApi"]("http://" + host + ":3001/api/v2", self.token)
                self.assertFalse(any(isinstance(h, ProxyHandler) and h.proxies
                                     for h in api.opener.handlers))

    def test_refuses_remote_cleartext_and_userinfo(self):
        for url in ("http://example.org", "http://127.0.0.1.example.org", "https://a@localhost",
                    "http://localhost:3001?token=value", "http://127.0.0.1/a#b"):
            with self.subTest(url=url), self.assertRaises(ValueError):
                client["CampaignApi"](url, self.token)

    def test_refuses_malformed_credentials(self):
        self.token.write_text("a" * 44 + "\nsecond")
        with self.assertRaises(ValueError):
            client["CampaignApi"]("https://example.org", self.token)

    def test_authorizes_without_following_redirects(self):
        api = client["CampaignApi"]("http://127.0.0.1:3001/api/v2/", self.token)
        with patch.object(api.opener, "open") as send:
            send.return_value.__enter__.return_value.read.return_value = b'{"ok":1}'
            self.assertEqual(client["fetch"](api, "/demo"), {"ok": 1})
            request = send.call_args.args[0]
            self.assertEqual(request.full_url, "http://127.0.0.1:3001/api/v2/jobs/demo")
            self.assertEqual(request.get_header("Authorization"), "Bearer " + "a" * 43)
            with self.assertRaises(HTTPError):
                client["NoRedirect"]().redirect_request(request, None, 307, "redirect", {}, "https://elsewhere.org")


if __name__ == "__main__":
    unittest.main()
