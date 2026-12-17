#!/usr/bin/env python3
"""Pilotage des campagnes par l’API v2. Le service reste propriétaire des calculs."""
import argparse
import json
import math
from pathlib import Path
import re
import sys
import time
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener


def job_id(value):
    if not re.fullmatch(r"[a-zA-Z0-9_-]{1,80}", value):
        raise ValueError("Identifiant invalide")
    return value


class NoRedirect(HTTPRedirectHandler):
    """Do not replay campaign submissions or credentials at another endpoint."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise HTTPError(req.full_url, code, "Redirection refusée", headers, fp)


class CampaignApi:
    def __init__(self, base, token_file=None):
        self.base = base.rstrip("/")
        url = urlsplit(self.base)
        if (url.scheme not in ("http", "https") or not url.hostname or url.username is not None
                or url.query or url.fragment or "\\" in self.base):
            raise ValueError("URL d’API invalide")
        self.headers = {"Content-Type": "application/json"}
        if token_file is not None:
            if url.scheme != "https" and url.hostname not in ("localhost", "127.0.0.1", "::1"):
                raise ValueError("HTTPS requis pour transmettre un jeton hors boucle locale")
            with token_file.open("rb") as source:
                token = source.read(131)
            if not re.fullmatch(rb"[A-Za-z0-9_-]{43,128}(?:\r?\n)?", token):
                raise ValueError("Fichier de jeton invalide")
            self.headers["Authorization"] = "Bearer " + token.rstrip().decode("ascii")
        # A local credential may travel in cleartext only on the loopback interface.
        local = url.hostname in ("localhost", "127.0.0.1", "::1")
        self.opener = (build_opener(ProxyHandler({}), NoRedirect()) if local
                       else build_opener(NoRedirect()))


def fetch(api, path, body=None):
    data = None if body is None else json.dumps(body, allow_nan=False).encode()
    request = Request(api.base + "/jobs" + path, data=data, headers=api.headers)
    try:
        with api.opener.open(request, timeout=120) as response:
            return json.load(response)
    except HTTPError as error:
        if "Authorization" in api.headers:
            raise ValueError(f"HTTP {error.code} sur la campagne protégée") from error
        raise ValueError(f"HTTP {error.code} {error.read(500).decode(errors='replace')}") from error


def emit(record):
    print(json.dumps(record, ensure_ascii=False, allow_nan=False, separators=(",", ":")), flush=True)


def collect(api, job):
    """Emit blocks followed by the only terminal record. A truncated file lacks this record."""
    key = job_id(job["id"])
    if job["status"] != "completed":
        emit({"job": job})
        return 3
    cursor = count = 0
    last = None
    while cursor < job["block_count"]:
        page = fetch(api, f"/{key}/blocks?after={cursor}&limit=4")
        if page["id"] != key or not page["blocks"]:
            raise ValueError("Page inattendue ou incomplète")
        for record in page["blocks"]:
            cursor += 1
            if record["number"] != cursor:
                raise ValueError("Bloc manquant ou répété")
            block = record["block"]
            times = block["times_s"]
            if not 1 <= len(times) <= 16:
                raise ValueError("Nombre de pas invalide")
            for instant in times:
                if not math.isfinite(instant) or instant <= (last or 0):
                    raise ValueError("Instants invalides ou répétés")
                count += 1
                last = instant
            outputs = [frame["time_s"] for frame in block["outputs"]]
            if outputs != sorted(set(outputs)) or not set(outputs).issubset(times):
                raise ValueError("Les sorties ne correspondent pas aux pas acceptés")
            emit(record)
        expected = cursor if cursor < job["block_count"] else None
        if page["next_after"] != expected:
            raise ValueError("Curseur incohérent")
    result = job["result"]
    if (cursor != job["block_count"] or count != result["accepted_step_count"]
            or last != result["last_accepted_time_s"]):
        raise ValueError("Le bilan ne correspond pas au nombre de blocs, de pas ou au dernier instant")
    emit({"job": job})
    return 0 if result["status"] == "converged" else 2


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--api", default="http://127.0.0.1:3001/api/v2")
    parser.add_argument("--token-file", type=Path, help="Fichier local du jeton personnel D06")
    actions = parser.add_subparsers(dest="action", required=True)
    for name in ("submit", "status", "cancel", "collect"):
        command = actions.add_parser(name)
        command.add_argument("id", type=job_id)
        if name == "submit":
            command.add_argument("request", type=Path, help="Fichier de requête transitoire batch")
        if name == "collect":
            command.add_argument("--timeout", type=int, default=600, help="Délai d’attente en secondes")
    args = parser.parse_args()
    api = CampaignApi(args.api, args.token_file)
    if args.action == "submit":
        payload = json.loads(args.request.read_text(encoding="utf-8"))
        job = fetch(api, "", {"id": args.id, "request": payload})
    elif args.action == "cancel":
        job = fetch(api, f"/{args.id}/cancel", {})
    else:
        job = fetch(api, f"/{args.id}")
    if job["id"] != args.id:
        raise ValueError("Identifiant inattendu")
    if args.action == "collect":
        deadline = time.monotonic() + args.timeout
        while job["status"] in ("queued", "running"):
            if time.monotonic() >= deadline:
                raise TimeoutError("Attente expirée, le calcul reste dans la file")
            time.sleep(1)
            job = fetch(api, f"/{args.id}")
            if job["id"] != args.id:
                raise ValueError("Identifiant inattendu")
        return collect(api, job)
    emit(job)
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(error, file=sys.stderr)
        sys.exit(1)
