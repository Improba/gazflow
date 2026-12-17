#!/usr/bin/env python3
"""Exercer deux binaires GazFlow sur des bases jetables, sans installation persistante."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
import copy
from hashlib import file_digest, sha256
from http.client import HTTPConnection
from io import BytesIO
import json
import os
from pathlib import Path
import platform
import runpy
import secrets
import sqlite3
import subprocess
import sys
import tempfile
from threading import Barrier
from time import monotonic, sleep
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts/d07"))
from recette_d07 import STARTED, build_access

DEMO = runpy.run_path(str(ROOT / "scripts/validate-demo-studies.py"))
require = DEMO["require"]
encode = DEMO["encode"]
NETWORK = "/networks/GasLib-11"
HISTORICAL = {
    "schema_version": "gazflow-export/v1",
    "simulation": {"id": "test-e07", "model": {"version": "0.2.0"}},
    "units": {"pressure": "bar", "flow": "m3/s"},
    "results": {"pressures": [{"node_id": "P", "pressure": 66.3}],
                "flows": [{"pipe_id": "C", "flow": -10.0, "direction": "reverse"}]},
    "stats": {"node_count": 1, "pipe_count": 1},
}


def checksum(path):
    with path.open("rb") as file:
        return file_digest(file, "sha256").hexdigest()


def later_schema(blob):
    pieces = DEMO["archive_parts"](blob)
    manifest = json.loads(pieces["manifest.json"])
    pieces["manifest.json"] = encode(manifest | {"schema_version": "gazflow-study/v99"})
    output = BytesIO()
    with ZipFile(output, "w") as archive:
        for name, body in pieces.items():
            archive.writestr(name, body)
    return output.getvalue()


def compare_results(before, after):
    require(before["run_id"] != after["run_id"], "identifiant réutilisé après rejeu")
    old, new = map(DEMO["comparable"], (before, after))
    changed = [key for key in old.keys() | new.keys()
               if key not in old or key not in new or encode(old[key]) != encode(new[key])]
    require(not changed, f"écart de rejeu sur {sorted(changed)}")
    return sha256(encode(old)).hexdigest()


def edited(document, elevation_delta):
    network = copy.deepcopy(document["network"])
    network["nodes"][0]["elevation_m"] += elevation_delta
    return {"base_sha256": document["network_sha256"], "network": network}


def winner(outcomes, persisted):
    statuses = [code for code, _ in outcomes]
    require(sorted(statuses) == [200, 409], f"statuts concurrents {statuses}")
    index = statuses.index(200)
    require(outcomes[1 - index][1].get("field") == "base_sha256", "motif du conflit incorrect")
    require(outcomes[index][1] == persisted, "révision gagnante absente du stockage")
    return index


class Api:
    def __init__(self, port, tokens):
        self.port = port
        self.tokens = tokens

    def send(self, route, method="GET", body=None, actor="reader"):
        headers = {"Content-Type": "application/zip" if isinstance(body, bytes) else "application/json"}
        if self.tokens and actor:
            headers["Authorization"] = "Bearer " + (self.tokens / f"{actor}.token").read_text()
        with closing(HTTPConnection("127.0.0.1", self.port, timeout=90)) as http:
            http.request(method, "/api/v2" + route, encode(body) if isinstance(body, dict) else body, headers)
            response = http.getresponse()
            raw = response.read()
            if response.headers.get_content_type() == "application/json":
                return response.status, json.loads(raw)
            return response.status, raw

    def call(self, route, method="GET", body=None, actor="reader", expected=200):
        status, value = self.send(route, method, body, actor)
        if expected != status:
            field = value.get("field") if isinstance(value, dict) else None
            raise ValueError(f"{method} {route}, HTTP {status}, attendu {expected}, champ {field}")
        return value


def environment(db, registry=None):
    env = dict(os.environ, GAZFLOW_DB_PATH=str(db), GAZFLOW_PORT="0", RUST_LOG="info",
               GAZFLOW_MAX_CONCURRENT_SIMULATIONS="1", OMP_NUM_THREADS="1")
    env.pop("GAZFLOW_ACCESS_FILE", None)
    if registry is not None:
        env["GAZFLOW_ACCESS_FILE"] = str(registry)
    return env


@contextmanager
def serve(root, binary, db, name, protected=False, catalog=False):
    work = root / name
    work.mkdir()
    if catalog:
        (work / "dat").symlink_to(ROOT / "back/dat", target_is_directory=True)
    env = environment(db, root / "access.json" if protected else None)
    log = work / "startup.log"
    with log.open("xb") as file:
        child = subprocess.Popen([binary], cwd=work, env=env, stdout=file, stderr=subprocess.STDOUT)
    try:
        until = monotonic() + 15
        while monotonic() < until:
            require(child.poll() is None, f"{name}, arrêt du serveur {child.returncode}")
            if started := STARTED.search(log.read_text(encoding="utf-8")):
                api = Api(int(started[1]), root / "tokens" if protected else None)
                if protected:
                    api.call("/identity", actor=None, expected=401)
                    require(api.call("/identity")["protected"] is True, "protection absente")
                    info = api.call("/admin/versions", actor="admin")
                    require(info["sqlite_schema_version"] == 4, "migration absente")
                yield api
                return
            sleep(.02)
        raise TimeoutError(f"{name}, délai de démarrage dépassé")
    finally:
        if child.poll() is None:
            child.terminate()
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


def register(root):
    registry, tokens = build_access(root)
    config = json.loads(registry.read_bytes())
    token = secrets.token_urlsafe(32)
    (tokens / "second.token").write_text(token)
    config["principals"].append({"id": "second-editor", "role": "editor",
                                 "token_sha256": sha256(token.encode()).hexdigest()})
    registry.write_bytes(encode(config))


def version(path):
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        require(db.execute("PRAGMA integrity_check").fetchall() == [("ok",)], "intégrité SQLite")
        require(not db.execute("PRAGMA foreign_key_check").fetchall(), "clé étrangère invalide")
        history = db.execute("SELECT version FROM v2_store_migrations ORDER BY version").fetchall()
        require(history == [(i,) for i in range(1, len(history) + 1)], "historique de migration incomplet")
        return len(history)


def maintenance(root, binary, action, source, destination):
    proc = subprocess.run([binary, action, source, destination], cwd=root,
                          check=True, timeout=30, capture_output=True)
    return json.loads(proc.stdout)


def produce(api, label, binary_hash):
    witness = ROOT / f"docs/science/validation/demo/commandes/gaslib11-{label}-commandes.json"
    document = api.call(NETWORK)
    study = DEMO["fixed_request"](json.loads(witness.read_bytes()), ROOT, label, document)
    result = api.call("/simulate/transient", "POST", study)
    require(result["status"] == "converged", f"{label}, exécution incomplète")
    DEMO["check_summary"](result, study["duration_s"])
    path = "/runs/" + result["run_id"]
    blob = api.call(path + "/study")
    export = api.call(path + "/export")
    require(export["schema_version"] == "gazflow-export/v2" and export["result"] == result,
            "résultats exportés différents")
    pieces = DEMO["archive_parts"](blob)
    engine = json.loads(pieces["engine.json"])
    require(engine["binary_sha256"] == binary_hash, "binaire de l’archive non identifié")
    return {"zip": blob, "export": export, "path": path, "engine": engine}


def migrated(api, archive, revision):
    require(api.call(archive["path"] + "/study") == archive["zip"], "ZIP stocké altéré")
    require(api.call(archive["path"] + "/export") == archive["export"], "export stocké altéré")
    require(api.call(NETWORK) == revision, "révision réseau altérée")


def replay(api, archive, current_hash):
    blob = archive["zip"]
    result = api.call("/studies/replay", "POST", blob, "editor")
    same = compare_results(archive["export"]["result"], result)
    path = "/runs/" + result["run_id"]
    require(api.call(path + "/export")["result"] == result, "rejeu non archivé")
    before = DEMO["archive_parts"](blob)
    after = DEMO["archive_parts"](api.call(path + "/study"))
    for name in ("network.json", "scenario.json", "calendar.json", "publication.json"):
        require(before[name] == after[name], f"pièce modifiée, {name}")
    require(json.loads(after["engine.json"])["binary_sha256"] == current_hash,
            "binaire du rejeu incorrect")
    return {"archive_sha256": sha256(blob).hexdigest(), "result_sha256_without_id": same,
            "engine": archive["engine"], "accepted_steps": result["accepted_step_count"],
            "end_s": result["last_accepted_time_s"]}


def clean_install(api, sources, current_hash):
    require(api.call("/runs") == [] and api.call("/networks")["networks"] == [],
            "installation déjà peuplée")
    legacy = api.call("/exports/read", "POST", HISTORICAL)
    require(legacy["original"] == HISTORICAL and legacy["compatibility"] == "modèle 0.x, non comparable",
            "export historique perdu ou présenté comme comparable")
    for archive in sources.values():
        require(api.call("/exports/read", "POST", archive["export"]) == archive["export"],
                "export v2 mal relu")
    sample = sources["jour"]["zip"]
    api.call("/studies/replay", "POST", sample, "reader", expected=403)
    corrupted = api.call("/studies/replay", "POST", DEMO["altered_archive"](sample), "editor", expected=400)
    unknown = api.call("/studies/replay", "POST", later_schema(sample), "editor", expected=400)
    require(corrupted["field"] == "scenario.json" and "SHA-256" in corrupted["reason"]
            and unknown["field"] == "schema_version", "mauvais motifs de refus")
    require(api.call("/runs") == [], "refus avec publication")
    results = {label: replay(api, source, current_hash) for label, source in sources.items()}
    require(len(api.call("/runs")) == len(sources), "nombre de rejeux incorrect")
    return {"replayed": results, "legacy_export": legacy["compatibility"],
            "refusals": {"reader_replay": 403, "invalid_digest": corrupted, "future_version": unknown}}


def compete(api, revision):
    history = NETWORK + "/revisions"
    before = api.call(history)
    gate = Barrier(2)
    actors = ("editor", "second")
    candidates = [edited(revision, 1), edited(revision, 2)]

    def commit(index):
        gate.wait(timeout=5)
        return api.send(NETWORK, "PUT", candidates[index], actors[index])

    with ThreadPoolExecutor(max_workers=2) as pool:
        outcomes = list(pool.map(commit, range(2)))
    persisted = api.call(NETWORK)
    index = winner(outcomes, persisted)
    require(persisted["network"] == candidates[index]["network"], "contenu non conforme")
    after = api.call(history)
    require(after["revisions"][1:] == before["revisions"]
            and after["revisions"][0]["parent_revision_id"] == before["current_revision_id"],
            "révision supplémentaire ou chaîne rompue")
    events = api.call("/admin/audit", actor="admin")["events"]
    logged = [(e["actor"], e["http_status"]) for e in events if e["method"] == "PUT"]
    expected = [(actor, reply[0]) for actor, reply in zip(("d07-editor", "second-editor"), outcomes)]
    require(sorted(logged) == sorted(expected), "audit de concurrence incomplet")
    return persisted, {"actors_and_statuses": expected, "baseline": revision["network_sha256"],
                       "winner": persisted["network_sha256"], "added_revisions": 1}


def exercise(root, previous, current, report):
    register(root)
    old_db = root / "initial.sqlite"
    new_db = root / "upgrade.sqlite"
    snap = root / "before"
    archives = {}
    report["stage"] = "install_previous"
    with serve(root, previous, old_db, "legacy", catalog=True) as api:
        archives["jour"] = produce(api, "jour", report["previous_sha256"])
        versioned = api.call(NETWORK, "PUT", edited(api.call(NETWORK), 1))
        migrated(api, archives["jour"], versioned)
    require(version(old_db) == 3, "le premier binaire doit écrire le schéma SQLite 3")
    initial_bytes = checksum(old_db)
    manifest = maintenance(root, current, "backup", old_db, snap)
    evidence = manifest["evidence"]
    require(evidence["schema_version"] == 3 and evidence["study_archives"] == 1
            and evidence["network_revisions"] == 2, "périmètre de sauvegarde inattendu")
    report["before_upgrade"] = manifest

    report["stage"] = "new_local"
    local_db = root / "local.sqlite"
    with serve(root, current, local_db, "local", catalog=True) as api:
        require(api.call("/identity") == {"protected": False, "role": None, "actor": None},
                "édition locale attendue")
        require(api.call("/runs") == [], "base locale non vierge")
        archives["pointe"] = produce(api, "pointe", report["current_sha256"])
    require(version(local_db) == 4, "base locale sans migration 4")

    report["stage"] = "new_protected"
    fresh_db = root / "fresh.sqlite"
    with serve(root, current, fresh_db, "clean", protected=True) as api:
        report["clean"] = clean_install(api, archives, report["current_sha256"])

    report["stage"] = "upgrade"
    require(maintenance(root, current, "restore", snap, new_db) == manifest, "copie v3 incohérente")
    require(version(new_db) == 3, "la restauration ne doit pas migrer la copie")
    with serve(root, current, new_db, "updated", protected=True) as api:
        migrated(api, archives["jour"], versioned)
        report["stage"] = "concurrent_editors"
        persisted, report["conflict"] = compete(api, versioned)
        report["added_run"] = replay(api, archives["pointe"], report["current_sha256"])
    require(version(new_db) == 4, "base migrée illisible")
    with serve(root, current, new_db, "reopened", protected=True) as api:
        migrated(api, archives["jour"], persisted)
        require(len(api.call("/runs")) == 2, "résultats absents au redémarrage")

    report["stage"] = "downgrade_refusal"
    current_snap = root / "after"
    post = maintenance(root, current, "backup", new_db, current_snap)
    report["after_upgrade"] = post
    require(post["evidence"]["protected"] and post["evidence"]["network_revisions"] == 3
            and post["evidence"]["study_archives"] == 2, "apports postérieurs non observés")
    disposable = root / "incompatible.sqlite"
    maintenance(root, current, "restore", current_snap, disposable)
    env = environment(disposable)
    env["GAZFLOW_PORT"] = "invalid"
    # If downgrade unexpectedly works, a deliberately invalid port prevents listening.
    proc = subprocess.run([previous], cwd=root, env=env, capture_output=True, timeout=15)
    require(proc.returncode != 0 and b"version SQLite v2 inconnue : 4" in proc.stderr,
            "refus explicite de la version 4 par le binaire précédent absent")
    require(version(disposable) == 4, "version réécrite pendant le refus")

    report["stage"] = "rollback"
    rollback_db = root / "rollback.sqlite"
    started = monotonic()
    require(maintenance(root, current, "restore", snap, rollback_db) == manifest,
            "sauvegarde initiale non restaurée")
    with serve(root, previous, rollback_db, "rolled-back") as api:
        migrated(api, archives["jour"], versioned)
        require(len(api.call("/runs")) == 1, "résultats postérieurs confondus avec la capture")
        report["rollback_s"] = monotonic() - started
    require(version(rollback_db) == 3 and checksum(old_db) == initial_bytes,
            "ancienne base modifiée ou version de retour incorrecte")
    require(checksum(snap / "studies.sqlite") == manifest["sha256"]
            and checksum(current_snap / "studies.sqlite") == post["sha256"], "captures altérées")
    report["rollback"] = {
        "sqlite_schema_version": 3, "anonymous_only": True, "incompatible_v4_rejected": True,
        "older_zip_unchanged": True, "older_result_unchanged": True,
        "excluded_since_snapshot": {key: post["evidence"][key] - evidence[key]
                                    for key in ["study_archives", "network_revisions", "audit_events"]},
    }
    report["stage"] = "complete"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path, help="binaire avant D06, SQLite 3")
    parser.add_argument("current", type=Path, help="binaire avec D06, SQLite 4")
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    require(sys.platform == "linux", "cible de banc limitée à Linux")
    os.umask(0o077)
    previous = args.previous.resolve(strict=True)
    current = args.current.resolve(strict=True)
    report = {"schema": "gazflow-deployment/v1", "passed": False, "stage": "startup",
              "machine": platform.machine(), "kernel": platform.release(),
              "affinity": sorted(os.sched_getaffinity(0)),
              "previous_sha256": checksum(previous), "current_sha256": checksum(current)}
    with args.report.open("x", encoding="utf-8") as output:
        try:
            require(report["previous_sha256"] != report["current_sha256"],
                    "deux binaires distincts requis")
            require((ROOT / "back/dat/GasLib-11.net").is_file(), "GasLib-11 absent")
            with tempfile.TemporaryDirectory(prefix="gazflow-e07-") as name:
                exercise(Path(name), previous, current, report)
            report["passed"] = True
        except Exception as error:
            report["failure"] = str(error)
            raise
        finally:
            json.dump(report, output, ensure_ascii=False, indent=2, allow_nan=False)
            output.write("\n")


if __name__ == "__main__":
    main()
