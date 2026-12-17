#!/usr/bin/env python3
"""Exercer les migrations GazFlow 3, 4 et 5 sur des bases jetables."""

import argparse
from collections import Counter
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
DOWNGRADE = {
    3: "version SQLite v2 inconnue : {version}",
    4: "historique de migrations SQLite inconnu ou incomplet, version {version}",
}
BASE_TABLES = ("v2_runs", "v2_study_archives", "v2_network_revisions", "v2_network_heads",
               "v2_network_nominations", "v2_jobs", "v2_job_blocks")
PROTECTED_TABLES = ("v2_access_policy", "v2_access_audit", "v2_run_approvals")
CONNECTOR_TABLES = ("v2_connector_grants", "v2_connector_attestations")
# Only this extra witness binds the three exact debug builds. The historical
# recipes continue to accept other distinct binaries of the required schemas.
R22_BINARIES = {
    "previous_sha256": "b20f565bdcfd566d7e26d3c43cab75a743a9da5914128cf1bcdb489f9866d4ee",
    "current_sha256": "0367c5ece9d414bf5dd3c9d8ac9bc632a7c6f3c661518997c2dbb96d8d6e8e0c",
    "sqlite_five_sha256": "ade24ee646a670364a441ad7dae13268cb02445c528bc9536777f9b33d4d03bb",
}
R22_REVISION = "ce23221a712ee2b83fd646bb00bbfc35fa62ac32"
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


def compare_five(before, after, scenario):
    additions = {"calendar_origin", "initial_equilibrium"}
    require(not additions.intersection(before) and additions.issubset(after),
            "ajouts calendar_origin et initial_equilibrium attendus uniquement au rejeu R22")
    # Keep the bytewise canonical comparison for every original field and
    # reject any other addition. A10 checks the UTC origin against the ZIP.
    original = {key: value for key, value in after.items() if key not in additions}
    digest = compare_results(before, original)
    DEMO["check_replay_result"](before, original | {"calendar_origin": after["calendar_origin"]}, scenario, "R22")
    equilibrium = after["initial_equilibrium"]
    options = before["model_stamp"]["solver_options"]
    relative = options["relative_tolerance"]
    limits = {"scaled_residual": relative, "relative_mass_imbalance": options["continuity_tolerance"],
              "max_relative_pressure_mismatch": relative, "max_relative_density_mismatch": relative}
    require(isinstance(equilibrium, dict) and set(equilibrium) == set(limits) | {"is_equilibrium"}
            and equilibrium["is_equilibrium"] is True, "diagnostic d’équilibre initial R22 absent ou négatif")
    for key, limit in limits.items():
        value = equilibrium[key]
        require(type(value) in (float, int) and 0 <= value <= limit, f"équilibre R22 hors tolérance sur {key}")
    return digest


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
def serve(root, binary, db, name, protected=False, catalog=False, schema=4):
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
                    require(info["sqlite_schema_version"] == schema, f"schéma SQLite {schema} attendu")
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
        require(history and history == [(i,) for i in range(1, len(history) + 1)],
                "historique de migration absent ou incomplet")
        return len(history)


def database_inventory(path, schema):
    tables = BASE_TABLES
    if schema >= 4:
        tables += PROTECTED_TABLES
    if schema >= 5:
        tables += CONNECTOR_TABLES
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        inventory = {}
        for table in tables:
            rows = db.execute(f"SELECT * FROM {table}")
            inventory[table] = sorted(sha256(encode([
                {"blob_sha256": sha256(value).hexdigest()} if isinstance(value, bytes) else value
                for value in row
            ])).hexdigest() for row in rows)
    return inventory


def require_preserved(source, target, allow_append=()):
    for table, rows in source.items():
        require(table in target, f"table absente après migration ou restauration ({table})")
        if table in allow_append:
            match = Counter(rows) <= Counter(target[table])
        else:
            match = rows == target[table]
        require(match, f"lignes altérées après migration ou restauration ({table})")


def maintenance(root, binary, action, source, destination):
    proc = subprocess.run([binary, action, source, destination], cwd=root,
                          check=True, timeout=30, capture_output=True)
    return json.loads(proc.stdout)


def require_downgrade_refusal(process, previous_schema, target_schema):
    reason = DOWNGRADE[previous_schema].format(version=target_schema)
    require(process.returncode != 0 and reason.encode() in process.stderr,
            f"refus explicite de SQLite {target_schema} par le binaire {previous_schema} absent")
    return reason


def check_downgrade(root, binary, old_schema, database, target_schema):
    before = checksum(database)
    env = environment(database)
    # A deliberately invalid port prevents listening if an old binary accepts the copy.
    env["GAZFLOW_PORT"] = "invalid"
    proc = subprocess.run([binary], cwd=root, env=env, capture_output=True, timeout=15)
    reason = require_downgrade_refusal(proc, old_schema, target_schema)
    require(version(database) == target_schema and checksum(database) == before,
            "la copie a changé lors du refus du binaire précédent")
    return {"executable_schema": old_schema, "refused_schema": target_schema,
            "copy_sha256": before, "diagnostic": reason}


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


def replay(api, archive, current_hash, *, r22=None):
    blob = archive["zip"]
    start = monotonic()
    result = api.call("/studies/replay", "POST", blob, "editor")
    elapsed = monotonic() - start
    before = DEMO["archive_parts"](blob)
    if r22 is None:
        same = compare_results(archive["export"]["result"], result)
    else:
        r22["post_s"] = elapsed
        r22["destination_result_sha256_without_id"] = sha256(encode(DEMO["comparable"](result))).hexdigest()
        same = compare_five(archive["export"]["result"], result, json.loads(before["scenario.json"]))
        r22.update(initial_equilibrium=result["initial_equilibrium"], calendar_origin=result["calendar_origin"])
    path = "/runs/" + result["run_id"]
    require(api.call(path + "/export")["result"] == result, "rejeu non archivé")
    saved = api.call(path + "/study")
    after = DEMO["archive_parts"](saved)
    for name in ("network.json", "scenario.json", "calendar.json", "publication.json"):
        require(before[name] == after[name], f"pièce modifiée, {name}")
    engine = json.loads(after["engine.json"])
    require(engine["binary_sha256"] == current_hash, "binaire du rejeu incorrect")
    if r22 is not None:
        require(engine["revision"] == R22_REVISION and engine["profile"] == "debug",
                "révision ou profil du moteur R22 incorrect")
        r22.update(destination_engine=engine, destination_archive_sha256=sha256(saved).hexdigest())
    return {"archive_sha256": sha256(blob).hexdigest(), "result_sha256_without_id": same,
            "engine": archive["engine"], "accepted_steps": result["accepted_step_count"],
            "end_s": result["last_accepted_time_s"]}


def read_clean_exports(api, sources):
    require(api.call("/runs") == [] and api.call("/networks")["networks"] == [],
            "installation déjà peuplée")
    legacy = api.call("/exports/read", "POST", HISTORICAL)
    require(legacy["original"] == HISTORICAL and legacy["compatibility"] == "modèle 0.x, non comparable",
            "export historique perdu ou présenté comme comparable")
    for archive in sources.values():
        require(api.call("/exports/read", "POST", archive["export"]) == archive["export"],
                "export v2 mal relu")
    return legacy["compatibility"]


def refuse_untrusted(api, sample):
    api.call("/studies/replay", "POST", sample, "reader", expected=403)
    corrupted = api.call("/studies/replay", "POST", DEMO["altered_archive"](sample), "editor", expected=400)
    unknown = api.call("/studies/replay", "POST", later_schema(sample), "editor", expected=400)
    require(corrupted["field"] == "scenario.json" and "SHA-256" in corrupted["reason"]
            and unknown["field"] == "schema_version", "mauvais motifs de refus")
    require(api.call("/runs") == [], "refus avec publication")
    return {"reader_replay": 403, "invalid_digest": corrupted, "future_version": unknown}


def clean_install(api, sources, current_hash):
    legacy = read_clean_exports(api, sources)
    refusals = refuse_untrusted(api, sources["jour"]["zip"])
    results = {label: replay(api, source, current_hash) for label, source in sources.items()}
    require(len(api.call("/runs")) == len(sources), "nombre de rejeux incorrect")
    return {"replayed": results, "legacy_export": legacy, "refusals": refusals}


def replay_audit(events):
    rows = sorted((row for row in events if row["route"] == "/api/v2/studies/replay"), key=lambda row: row["id"])
    expected = [403, 400, 400] * 2 + [200, 200]
    require(len({row["id"] for row in rows}) == len(expected)
            and [row["http_status"] for row in rows] == expected, "audit des huit tentatives R22 incohérent")
    for row in rows:
        role = "reader" if row["http_status"] == 403 else "editor"
        require(row["method"] == "POST" and row["finished_at_utc"] and row["role"] == role
                and row["actor"] == "d07-" + role, "acteur ou clôture de l’audit R22 incorrect")
    return expected


def fresh_five(root, binary, archives, report):
    report["stage"] = "sqlite5_fresh"
    proof = report["sqlite5_fresh"] = {"archive_format": "gazflow-study/v1", "replayed": {}, "verified": 0}
    started = monotonic()
    try:
        workspace = protected_workspace(root, "r22")
        db = workspace / "fresh.sqlite"
        require(not db.exists() and set(archives) == {"jour", "pointe"}, "installation ou entrées R22 incorrectes")
        with serve(workspace, binary, db, "clean", protected=True, schema=5) as api:
            proof["legacy_export"] = read_clean_exports(api, archives)
            proof["refusals"] = {name: refuse_untrusted(api, archive["zip"]) for name, archive in archives.items()}
            require(api.call("/networks")["networks"] == [], "refus R22 avec installation réseau")
            for name, schema in (("jour", 3), ("pointe", 4)):
                source = archives[name]
                item = proof["replayed"][name] = {"source_schema": schema}
                try:
                    same = replay(api, source, report["sqlite_five_sha256"], r22=item)
                    require(same == report["clean"]["replayed"][name], "source ou valeurs différentes du témoin 4")
                    item.update(same)
                    proof["verified"] += 1
                except ValueError as exc:
                    # Preserve both diagnoses if a scientific comparison fails.
                    item["failure"] = str(exc)
            failures = [name + " " + row["failure"] for name, row in proof["replayed"].items() if "failure" in row]
            require(not failures, ", ".join(failures))
            proof["audit_statuses"] = replay_audit(api.call("/admin/audit", actor="admin")["events"])
            proof["published"] = len(api.call("/runs"))
        proof["sqlite_schema_version"] = version(db)
        inventory = database_inventory(db, 5)
        require(proof["sqlite_schema_version"] == 5 and not inventory["v2_run_approvals"]
                and len(inventory["v2_study_archives"]) == len(inventory["v2_runs"]) == proof["published"] == 2,
                "inventaire final R22 incorrect")
    finally:
        proof["elapsed_s"] = monotonic() - started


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


def approve_archive(api, archive):
    route = archive["path"] + "/approval"
    review = api.call(route)
    result = api.call(route, "POST", {"revision_sha256": review["revision_sha256"]}, "validator")
    require(result["revision_sha256"] == review["revision_sha256"]
            and result["approval"]["actor"] == "d07-validator", "approbation D06 absente ou différente")
    return result


def attest_archive_marker(api, archive):
    # This fixture exercises storage only. The digest covers the existing E07 archive.
    namespace = "/connectors/ingest/"
    grant = api.call(namespace + "authorization", "POST")
    manifest = sha256(archive["zip"]).hexdigest()
    proved = api.call(namespace + "attestation", "POST", {
        "grant_id": grant["grant_id"], "manifest_sha256": manifest,
    })
    require(proved["grant_id"] == grant["grant_id"] and proved["manifest_sha256"] == manifest
            and proved["audit_id"] > grant["audit_id"], "attestation SQLite 5 absente")
    return proved


def verify_restored_attestation(api, proof):
    namespace = "/connectors/publish/"
    grant = api.call(namespace + "authorization", "POST", actor="editor")
    proposal = sha256(encode({"test": "E07 restauration", "ingestion": proof["manifest_sha256"]})).hexdigest()
    receipt = api.call(namespace + "attestation", "POST", {
        "ingestion": {key: proof[key] for key in ("attestation_id", "manifest_sha256")},
        "publication": {"grant_id": grant["grant_id"], "manifest_sha256": proposal},
    }, "editor")
    require(receipt["grant_id"] == grant["grant_id"] and receipt["manifest_sha256"] == proposal
            and receipt["audit_id"] > grant["audit_id"], "attestation d’origine non reconnue après restauration")


def migrate_to_five(root, binaries, earlier, source_snapshot, source_manifest, archive, revision, approval):
    source_db = source_snapshot / "studies.sqlite"
    require(version(source_db) == earlier and checksum(source_db) == source_manifest["sha256"],
            "capture source absente ou altérée avant la migration 5")
    inventory = database_inventory(source_db, earlier)
    target = root / "migrated.sqlite"
    latest = binaries[5]
    require(maintenance(root, latest, "restore", source_snapshot, target) == source_manifest
            and version(target) == earlier, "la restauration doit conserver le schéma source")
    with serve(root, latest, target, "migrated", protected=True, schema=5) as api:
        migrated(api, archive, revision)
        if approval is not None:
            require(api.call(archive["path"] + "/approval") == approval, "approbation v4 altérée par la migration")
        proof = attest_archive_marker(api, archive)
    require(version(target) == 5, "migration vers SQLite 5 absente")
    new_inventory = database_inventory(target, 5)
    require_preserved(inventory, new_inventory, allow_append=("v2_access_audit",))
    require(all(len(new_inventory[table]) == 1 for table in CONNECTOR_TABLES), "trace de l’attestation v5 absente")

    post_snapshot = root / "after-five"
    post_manifest = maintenance(root, latest, "backup", target, post_snapshot)
    evidence = post_manifest["evidence"]
    require(evidence["schema_version"] == 5 and evidence["protected"] is True
            and evidence["connector_grants"] == evidence["connector_attestations"] == 1,
            "manifeste de sauvegarde 5 incomplet")
    refusals = {}
    for previous_schema in (3, 4):
        disposable = root / f"incompatible-with-{previous_schema}.sqlite"
        require(maintenance(root, latest, "restore", post_snapshot, disposable) == post_manifest,
                "copie 5 de contrôle incohérente")
        refusals[str(previous_schema)] = check_downgrade(root, binaries[previous_schema], previous_schema, disposable, 5)

    restored_five = root / "restored-five.sqlite"
    require(maintenance(root, latest, "restore", post_snapshot, restored_five) == post_manifest
            and version(restored_five) == 5, "restauration du schéma 5 incomplète")
    require_preserved(new_inventory, database_inventory(restored_five, 5))
    with serve(root, latest, restored_five, "restored-five", protected=True, schema=5) as api:
        migrated(api, archive, revision)
        if approval is not None:
            require(api.call(archive["path"] + "/approval") == approval, "approbation v4 altérée après restauration 5")
        verify_restored_attestation(api, proof)

    rollback_db = root / "rollback.sqlite"
    started = monotonic()
    require(maintenance(root, latest, "restore", source_snapshot, rollback_db) == source_manifest
            and version(rollback_db) == earlier, "restauration du schéma source incomplète")
    require_preserved(inventory, database_inventory(rollback_db, earlier))
    with serve(root, binaries[earlier], rollback_db, "rollback", protected=earlier == 4, schema=earlier) as api:
        migrated(api, archive, revision)
        if approval is not None:
            require(api.call(archive["path"] + "/approval") == approval, "approbation perdue au retour vers v4")
    duration = monotonic() - started
    require(version(rollback_db) == earlier and checksum(source_db) == source_manifest["sha256"]
            and checksum(post_snapshot / "studies.sqlite") == post_manifest["sha256"], "capture ou version de retour altérée")
    return {"source_schema": earlier, "destination_schema": 5, "before_upgrade": source_manifest,
            "after_upgrade": post_manifest, "downgrade_refusals": refusals, "rollback_s": duration,
            "rollback_schema": earlier, "rollback_protected": earlier == 4, "preserved_tables": list(inventory),
            "attestation_restored": True, "approval_preserved": approval is not None,
            "excluded_connector_grants": 1, "excluded_connector_attestations": 1}


def protected_workspace(root, name):
    """Provision independent credentials for this disposable migration branch."""
    folder = root / name
    folder.mkdir(mode=0o700)
    register(folder)
    return folder


def exercise_five(root, previous, current, latest, report, snapshots, archives, revisions):
    root.mkdir()
    binaries = {3: previous, 4: current, 5: latest}
    sources = protected_workspace(root, "source-v4")
    db_v4 = sources / "source.sqlite"
    report["stage"] = "sqlite5_prepare_protected_v4"
    require(maintenance(sources, current, "restore", snapshots[4], db_v4) == report["after_upgrade"],
            "source protégée v4 non restaurée")
    with serve(sources, current, db_v4, "reviewed", protected=True) as api:
        migrated(api, archives, revisions[4])
        approval = approve_archive(api, archives)
    v4_snapshot = sources / "approved"
    v4_manifest = maintenance(sources, current, "backup", db_v4, v4_snapshot)
    require(v4_manifest["evidence"]["schema_version"] == 4 and v4_manifest["evidence"]["protected"] is True
            and v4_manifest["evidence"]["approvals"] == 1, "source protégée v4 sans approbation")
    before = {3: (snapshots[3], report["before_upgrade"], None), 4: (v4_snapshot, v4_manifest, approval)}
    stages = report["sqlite5_migrations"] = {}
    for earlier, (snapshot, manifest, decision) in before.items():
        name = f"sqlite{earlier}_to_5"
        report["stage"] = name
        branch = protected_workspace(root, name)
        stages[name] = migrate_to_five(branch, binaries, earlier, snapshot, manifest, archives,
                                      revisions[earlier], decision)


def exercise(root, previous, current, report, sqlite_five=None):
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
    check_downgrade(root, previous, 3, disposable, 4)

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
    if sqlite_five is not None:
        report["sqlite3_to_4"] = "verified"
        exercise_five(root / "sqlite5", previous, current, sqlite_five, report,
                      {3: snap, 4: current_snap}, archives["jour"], {3: versioned, 4: persisted})
        if report["schema"] == "gazflow-deployment/v3":
            fresh_five(root, sqlite_five, archives, report)
    report["stage"] = "complete"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path, help="binaire avant D06, SQLite 3")
    parser.add_argument("current", type=Path, help="binaire avec D06, SQLite 4")
    parser.add_argument("report", type=Path)
    parser.add_argument("--sqlite-five", type=Path, help="binaire avec attestation D07, SQLite 5")
    parser.add_argument("--r22", action="store_true", help="rejeu supplémentaire sur SQLite 5 vierge, cible ce23221")
    args = parser.parse_args()
    if args.r22 and not args.sqlite_five:
        parser.error("--r22 exige --sqlite-five")
    require(sys.platform == "linux", "cible de banc limitée à Linux")
    os.umask(0o077)
    previous = args.previous.resolve(strict=True)
    current = args.current.resolve(strict=True)
    latest = args.sqlite_five.resolve(strict=True) if args.sqlite_five else None
    report = {"schema": "gazflow-deployment/v2" if latest else "gazflow-deployment/v1", "passed": False, "stage": "startup",
              "machine": platform.machine(), "kernel": platform.release(),
              "affinity": sorted(os.sched_getaffinity(0)),
              "previous_sha256": checksum(previous), "current_sha256": checksum(current)}
    binaries = {report["previous_sha256"], report["current_sha256"]}
    if latest:
        report["sqlite_five_sha256"] = checksum(latest)
        binaries.add(report["sqlite_five_sha256"])
    if args.r22:
        report["schema"] = "gazflow-deployment/v3"
    with args.report.open("x", encoding="utf-8") as output:
        try:
            require(len(binaries) == (3 if latest else 2), "un binaire distinct par schéma requis")
            if args.r22:
                for key, expected in R22_BINARIES.items():
                    require(report[key] == expected, f"empreinte R22 inattendue pour {key}")
            require((ROOT / "back/dat/GasLib-11.net").is_file(), "GasLib-11 absent")
            with tempfile.TemporaryDirectory(prefix="gazflow-e07-") as name:
                exercise(Path(name), previous, current, report, latest)
            report["passed"] = True
        except Exception as error:
            report["failure"] = str(error)
            raise
        finally:
            json.dump(report, output, ensure_ascii=False, indent=2, allow_nan=False)
            output.write("\n")


if __name__ == "__main__":
    main()
