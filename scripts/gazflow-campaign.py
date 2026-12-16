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
from urllib.request import Request, urlopen


def job_id(value):
    if not re.fullmatch(r"[a-zA-Z0-9_-]{1,80}", value):
        raise ValueError("Identifiant invalide")
    return value


def fetch(api, path, body=None):
    data = None if body is None else json.dumps(body, allow_nan=False).encode()
    request = Request(api + "/jobs" + path, data=data, headers={"Content-Type": "application/json"})
    try:
        with urlopen(request, timeout=120) as response:
            return json.load(response)
    except HTTPError as error:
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
    actions = parser.add_subparsers(dest="action", required=True)
    for name in ("submit", "status", "cancel", "collect"):
        command = actions.add_parser(name)
        command.add_argument("id", type=job_id)
        if name == "submit":
            command.add_argument("request", type=Path, help="Fichier de requête transitoire batch")
        if name == "collect":
            command.add_argument("--timeout", type=int, default=600, help="Délai d’attente en secondes")
    args = parser.parse_args()
    api = args.api.rstrip("/")
    url = urlsplit(api)
    if url.scheme not in ("http", "https") or not url.netloc or url.query or url.fragment:
        parser.error("URL d’API invalide")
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
