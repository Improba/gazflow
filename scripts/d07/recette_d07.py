"""Exécute le témoin D07 dans un conteneur réseau isolé, avec des identités jetables."""

import argparse
from contextlib import contextmanager
from hashlib import sha256
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import re
from secrets import token_urlsafe
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic, sleep

HERE = Path(__file__).resolve().parent
STARTED = re.compile(r"API disponible sur http://localhost:(\d+)(?:\x1b\[[0-9;]*m)*\r?\n")


def build_access(root):
    tokens = root / "tokens"
    tokens.mkdir(mode=0o700)
    principals = []
    for role in ("reader", "editor", "validator", "admin"):
        token = token_urlsafe(32)
        (tokens / f"{role}.token").write_text(token, encoding="ascii")
        principals.append({"id": f"d07-{role}", "role": role,
                           "token_sha256": sha256(token.encode("ascii")).hexdigest()})
    access = root / "access.json"
    access.write_text(json.dumps({"principals": principals}), encoding="ascii")
    return access, tokens


@contextmanager
def serve(binary, directory, access=None):
    directory.mkdir()
    env = dict(os.environ, GAZFLOW_DB_PATH=str(directory / "audit.sqlite"), GAZFLOW_PORT="0",
               GAZFLOW_MAX_CONCURRENT_SIMULATIONS="1", RUST_LOG="info")
    env.pop("GAZFLOW_ACCESS_FILE", None)
    if access is not None:
        env["GAZFLOW_ACCESS_FILE"] = str(access)
    log = directory / "server.log"
    with log.open("wb") as handle:
        process = subprocess.Popen([str(binary)], cwd=directory, env=env,
                                   stdout=handle, stderr=subprocess.STDOUT)
    try:
        deadline = monotonic() + 10
        while monotonic() < deadline:
            if process.poll() is not None:
                raise RuntimeError(f"arrêt du serveur de recette, statut {process.returncode}")
            if started := STARTED.search(log.read_text(encoding="utf-8")):
                port = int(started[1])
                health = HTTPConnection("127.0.0.1", port, timeout=2)
                try:
                    health.request("GET", "/api/health")
                    if health.getresponse().status != 200:
                        raise RuntimeError("sonde du serveur de recette en échec")
                finally:
                    health.close()
                yield f"http://127.0.0.1:{port}"
                return
            sleep(0.01)
        raise RuntimeError("démarrage du serveur de recette hors délai")
    finally:
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def check_refusal(root, url, tokens, replay, message):
    output = root / "autorisation-refusee"
    result = subprocess.run(
        [sys.executable, "-B", str(HERE / "connecteurs.py"), "ingest", "--transport", "historian",
         "--input", str(root / "source-inexistante"), "--mapping", str(root / "mapping-inexistant"),
         "--replay-bin", str(replay), "--decision-ms", "160000", "--output", str(output),
         "--access-url", url, "--token-file", str(tokens / "reader.token")],
        capture_output=True, text=True, timeout=10, check=False,
    )
    if result.returncode != 2 or message not in result.stderr or output.exists():
        raise RuntimeError(f"échec du contrôle de refus D07 attendu ({message})")
    print(f"Refus vérifié ({message})", flush=True)


def run(server, replay, replay_d01):
    os.umask(0o077)
    with TemporaryDirectory(prefix="gazflow-d07-") as temporary:
        root = Path(temporary)
        access, tokens = build_access(root)
        observations = root / "d01"
        subprocess.run([str(replay_d01), str(observations)], cwd=root, check=True, timeout=30)
        with serve(server, root / "protected", access) as url:
            env = dict(os.environ, D07_REPLAY_BINARY=str(replay), D07_D01_OBSERVATIONS=str(observations),
                       D07_ACCESS_URL=url, D07_TOKEN_DIRECTORY=str(tokens))
            subprocess.run([sys.executable, "-B", "-m", "unittest", "discover", "-s", str(HERE), "-v"],
                           cwd=root, env=env, check=True, timeout=60)
        check_refusal(root, url, tokens, replay, "service d’autorisation D06 inaccessible")
        with serve(server, root / "unprotected") as url:
            check_refusal(root, url, tokens, replay, "autorisation D06 indisponible")
        print("Attestation D07 v3 vérifiée et réécriture coordonnée refusée", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server-bin", type=Path, required=True)
    parser.add_argument("--replay-bin", type=Path, required=True)
    parser.add_argument("--replay-d01-bin", type=Path, required=True)
    args = parser.parse_args()
    try:
        run(args.server_bin.resolve(strict=True), args.replay_bin.resolve(strict=True),
            args.replay_d01_bin.resolve(strict=True))
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        print(f"Recette D07 : {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
