"""Contrôles du banc D09, indépendants du démarrage du serveur."""

from contextlib import closing
from hashlib import sha256
import json
import math
import re
import sqlite3


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def digest(value):
    encoded = json.dumps(value, sort_keys=True, allow_nan=False, separators=(",", ":")).encode()
    return sha256(encoded).hexdigest()


def checkpoint(source, cursor, cut, expected_mapping, mapping):
    require(sha256(mapping).hexdigest() == expected_mapping, "correspondance modifiée")
    require(sha256(source).hexdigest() == cursor["source_sha256"], "source modifiée")
    lines = source.splitlines(keepends=True)
    require(0 < cut < len(lines) and cursor["next_sequence"] == cut + 1, "séquence incorrecte")
    prefix = b"".join(lines[:cut])
    require(len(prefix) == cursor["byte_offset"] and
            sha256(prefix).hexdigest() == cursor["prefix_sha256"], "préfixe altéré")


def inventory(path):
    # Only use on private, offline files. SQLite may need to recover the interrupted writer.
    queries = {
        "jobs": "SELECT id,* FROM v2_jobs ORDER BY id",
        "blocks": "SELECT job_id || '/' || number,* FROM v2_job_blocks ORDER BY job_id,number",
        "audit": "SELECT id,* FROM v2_access_audit ORDER BY id",
    }
    with closing(sqlite3.connect(path.as_uri() + "?mode=rw", uri=True)) as db:
        db.execute("PRAGMA query_only=ON")
        result = {name: {str(key): digest(row) for key, *row in db.execute(sql)}
                  for name, sql in queries.items()}
    return result


def inventory_loss(snapshot, restored, live):
    losses = {}
    for table, rows in snapshot.items():
        require(rows == restored[table], f"écart de restauration, table {table}")
        require(rows.keys() <= live[table].keys(), f"ligne supprimée sur la source, table {table}")
        if table != "jobs":
            require(all(live[table][key] == value for key, value in rows.items()),
                    f"historique modifié après capture, table {table}")
        losses[table] = sorted(live[table].keys() - rows.keys())
    return losses


def summarize(job, blocks, horizon, outputs):
    result = job["result"]
    require(job["status"] == "completed" and result["status"] == "converged",
            "étude non convergée")
    require(len(blocks) == job["block_count"] > 0, "blocs manquants")
    times, frames = [], []
    for number, record in enumerate(blocks, 1):
        block = record["block"]
        require(record["number"] == number and 1 <= len(block["times_s"]) <= 16,
                "discontinuité des blocs")
        require(re.fullmatch(r"[a-f0-9]{64}", block["checkpoint_sha256"]), "empreinte invalide")
        times.extend(block["times_s"])
        frames.extend(frame["time_s"] for frame in block["outputs"])
    require(all(math.isfinite(t) and t > 0 for t in times) and times == sorted(set(times)),
            "temps invalide ou dupliqué")
    require(len(times) == result["accepted_step_count"]
            and times[-1] == result["last_accepted_time_s"] == horizon, "horizon incomplet")
    require(frames == outputs and set(frames) <= set(times), "grille de sortie incomplète")
    return {"input_sha256": job["input_sha256"], "blocks": len(blocks), "steps": len(times),
            "outputs": len(frames), "horizon_s": times[-1], "blocks_sha256": digest(blocks),
            "result_sha256": digest({key: value for key, value in result.items() if key != "run_id"})}


def compare(reference, resumed):
    require(reference == resumed, "écart entre trajectoire continue et reprise")
