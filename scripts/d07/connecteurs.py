"""Normalise des mesures locales via le rejeu D01 et publie vers un collecteur simulé."""

import argparse
from collections import Counter
from contextlib import closing
from dataclasses import dataclass
import hashlib
from http.client import HTTPConnection, HTTPException
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import tempfile
from time import monotonic_ns

ACCESS_URL = re.compile(r"http://(127\.0\.0\.1|\[::1\]):([0-9]{1,5})/?")
ACCESS_TOKEN = re.compile(rb"[A-Za-z0-9_-]{43,128}")
ACCESS_ACTOR = re.compile(r"[A-Za-z0-9_.@-]{1,64}")
ACCESS_ROLES = frozenset({"reader", "editor", "validator", "admin"})
FINGERPRINT = re.compile(r"[a-f0-9]{64}")
ACCESS_RESPONSE_LIMIT = 4096
JOURNAL_SCHEMA = "gazflow-d07-journal/v3"
CONTEXT_SCHEMA = "gazflow-d07-ingest-context/v2"
UNIT_ALIASES = {
    "Pa(a)": "pa_abs", "bar(a)": "bar_abs", "kg/s": "kg_s", "kg/h": "kg_h",
    "K": "kelvin", "degC": "celsius", "J": "joule", "kWh": "kwh", "W": "watt",
}
D01_UNITS = frozenset(UNIT_ALIASES.values())
PACKET_FIELDS = {
    "id", "point", "unit", "measured_utc_ms", "received_utc_ms", "revision",
    "quality", "value", "uncertainty_stddev",
}
PACKET_OPTIONAL = {"window_start_utc_ms", "civil"}


class ConnectorError(ValueError):
    """Entrée, configuration ou résultat refusé sur le banc."""


@dataclass(frozen=True)
class CompletedRun:
    journal: dict
    journal_sha256: str
    report: dict
    freshness: dict


def parse_json(data):
    def object_pairs(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ConnectorError(f"clé JSON dupliquée : {key}")
            result[key] = value
        return result

    def reject_constant(value):
        raise ConnectorError(f"valeur JSON non finie : {value}")

    return json.loads(data, object_pairs_hook=object_pairs, parse_constant=reject_constant)


def encoded(value):
    return (json.dumps(value, ensure_ascii=False, allow_nan=False, sort_keys=True) + "\n").encode()


def write_new(path, data):
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as handle:
            temporary = Path(handle.name)
            handle.write(data)
        os.link(temporary, path)
    finally:
        if temporary is not None:
            temporary.unlink()


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def regular_file(path):
    resolved = path.resolve(strict=True)
    if not resolved.is_file():
        raise ConnectorError(f"fichier ordinaire requis : {path}")
    return resolved


def json_object(raw, name):
    value = parse_json(raw)
    if not isinstance(value, dict):
        raise ConnectorError(f"objet JSON attendu : {name}")
    return value


def read_object(path):
    return json_object(regular_file(path).read_bytes(), path.name)


def access_identity(value):
    if not isinstance(value, dict) or set(value) != {"actor", "role", "audit_id", "grant_id"}:
        raise ConnectorError("identité ou audit d’autorisation D06 invalide")
    actor, role, audit_id = value["actor"], value["role"], value["audit_id"]
    if (not isinstance(actor, str) or not ACCESS_ACTOR.fullmatch(actor)
            or not isinstance(role, str) or role not in ACCESS_ROLES
            or type(audit_id) is not int or audit_id < 1 or not fingerprint(value["grant_id"])):
        raise ConnectorError("identité ou audit d’autorisation D06 invalide")
    return value


def fingerprint(value):
    return isinstance(value, str) and FINGERPRINT.fullmatch(value)


def access_response(args, action, payload=None):
    endpoint = ACCESS_URL.fullmatch(args.access_url)
    if endpoint is None or not 1 <= int(endpoint[2]) <= 65535:
        raise ConnectorError("adresse HTTP locale et port explicite requis pour D06")
    with regular_file(args.token_file).open("rb") as handle:
        token = handle.read(131).removesuffix(b"\n").removesuffix(b"\r")
    if not ACCESS_TOKEN.fullmatch(token):
        raise ConnectorError("format de jeton D06 invalide")

    with closing(HTTPConnection(endpoint[1].strip("[]"), int(endpoint[2]), timeout=5)) as access:
        try:
            headers = {"Authorization": "Bearer " + token.decode("ascii")}
            body = b""
            if payload is not None:
                headers["Content-Type"] = "application/json"
                body = encoded(payload)
            access.request("POST", f"/api/v2/connectors/{args.command}/{action}", body=body,
                           headers=headers)
            response = access.getresponse()
            if response.status == 401:
                raise ConnectorError("identification D06 refusée")
            if response.status == 403:
                raise ConnectorError("rôle D06 non habilité")
            if action == "attestation" and response.status == 409:
                raise ConnectorError("preuve D06 différente de l’audit d’origine")
            if response.status != 200:
                raise ConnectorError(f"autorisation D06 indisponible (HTTP {response.status})")
            body = response.read(ACCESS_RESPONSE_LIMIT + 1)
            audit_header = response.getheader("X-Gazflow-Audit-Id")
            content_type = response.headers.get_content_type()
        except (HTTPException, OSError) as error:
            raise ConnectorError("service d’autorisation D06 inaccessible") from error

    if content_type != "application/json" or len(body) > ACCESS_RESPONSE_LIMIT:
        raise ConnectorError("réponse d’autorisation D06 invalide")
    try:
        value = parse_json(body)
    except ValueError as error:
        raise ConnectorError("réponse d’autorisation D06 invalide") from error
    if (not isinstance(value, dict) or type(value.get("audit_id")) is not int
            or value["audit_id"] < 1 or audit_header != str(value["audit_id"])):
        raise ConnectorError("identité ou audit d’autorisation D06 invalide")
    return value


def authorize(args):
    return access_identity(access_response(args, "authorization"))


def verify_attestation(value, identity, manifest_sha256):
    if (not isinstance(value, dict) or set(value) != {"attestation_id", "audit_id", "grant_id", "manifest_sha256"}
            or not fingerprint(value["attestation_id"]) or type(value["audit_id"]) is not int
            or value["audit_id"] <= identity["audit_id"] or value["grant_id"] != identity["grant_id"]
            or value["manifest_sha256"] != manifest_sha256):
        raise ConnectorError("attestation D06 invalide pour cette autorisation et cette empreinte")
    return value


def attest(args, identity, manifest_sha256, ingestion=None):
    operation = {"grant_id": identity["grant_id"], "manifest_sha256": manifest_sha256}
    request = operation if ingestion is None else {
        "publication": operation,
        "ingestion": {key: ingestion[key] for key in ("attestation_id", "manifest_sha256")},
    }
    return verify_attestation(access_response(args, "attestation", request), identity, manifest_sha256)


def load_mapping(raw):
    mapping = json_object(raw, "correspondance D07")
    if (set(mapping) != {"schema_version", "archive", "points"}
            or mapping["schema_version"] != "gazflow-d07-mapping/v1"):
        raise ConnectorError("version ou structure de correspondance D07 invalide")
    archive, points = mapping["archive"], mapping["points"]
    if not isinstance(archive, dict) or {"sensors", "events"} & archive.keys():
        raise ConnectorError("métadonnées d’archive D01 invalides")
    if not isinstance(points, dict) or not points:
        raise ConnectorError("correspondances de points requises")
    sensor_ids = set()
    for source_id, point in points.items():
        if (not source_id.strip() or not isinstance(point, dict)
                or set(point) != {"input_unit", "sensor", "max_age_ms"}):
            raise ConnectorError(f"correspondance de point invalide : {source_id}")
        sensor, unit, age = point["sensor"], point["input_unit"], point["max_age_ms"]
        if not isinstance(sensor, dict) or not isinstance(unit, str):
            raise ConnectorError(f"capteur D01 et unité source requis : {source_id}")
        d01_unit = UNIT_ALIASES.get(unit, unit)
        if d01_unit not in D01_UNITS or d01_unit != sensor.get("unit"):
            raise ConnectorError(f"référentiel d’unité incohérent pour {source_id} : {unit}")
        sensor_id = sensor.get("id")
        if not isinstance(sensor_id, str) or not sensor_id.strip() or sensor_id in sensor_ids:
            raise ConnectorError(f"identifiant D01 invalide ou dupliqué : {source_id}")
        if type(age) is not int or age < 0:
            raise ConnectorError(f"limite de fraîcheur invalide : {source_id}")
        sensor_ids.add(sensor_id)
    return archive, points


def historian_packets(path):
    packets = parse_json(path.read_bytes())
    if not isinstance(packets, list):
        raise ConnectorError("l’historique doit contenir un tableau de paquets JSON")
    return packets


def sqlite_snapshot_state(path):
    if any(os.path.lexists(path.with_name(path.name + suffix))
           for suffix in ("-wal", "-shm", "-journal")):
        raise ConnectorError("instantané SQLite requis, présence d’un journal ou d’un WAL")
    stat = path.stat()
    return stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns


def sqlite_packets(path):
    # An immutable SQLite input must already have been frozen by its producer.
    source_state = sqlite_snapshot_state(path)
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro&immutable=1", uri=True)) as db:
        db.execute("PRAGMA query_only = ON")
        db.execute("PRAGMA trusted_schema = OFF")
        source_type = db.execute(
            "SELECT type FROM pragma_table_list('measurements') "
            "WHERE schema = 'main' AND name = 'measurements'"
        ).fetchone()
        if source_type != ("table",):
            raise ConnectorError("table ordinaire measurements requise dans l’instantané SQLite")
        columns = {
            name: (declared_type.upper(), not_null, primary_key, hidden)
            for _, name, declared_type, not_null, _, primary_key, hidden in
            db.execute("PRAGMA main.table_xinfo('measurements')")
        }
        if (set(columns) != {"sequence", "payload"}
                or columns["sequence"] not in {("INTEGER", 0, 1, 0), ("INTEGER", 1, 1, 0)}
                or columns["payload"] != ("TEXT", 1, 0, 0)):
            raise ConnectorError("colonnes SQLite attendues : sequence INTEGER PRIMARY KEY, "
                                 "payload TEXT NOT NULL")
        packets = []
        rows = db.execute("SELECT sequence, payload FROM measurements ORDER BY sequence")
        for expected, (sequence, payload) in enumerate(rows, start=1):
            if type(sequence) is not int or sequence != expected or not isinstance(payload, str):
                raise ConnectorError(f"ligne SQLite invalide, séquence attendue : {expected}")
            packets.append(parse_json(payload))
    if sqlite_snapshot_state(path) != source_state:
        raise ConnectorError("instantané SQLite modifié en cours de lecture")
    return packets


def scada_packets(path, output, cut, outage, transport_events):
    packets = []
    observed = hashlib.sha256()

    def receive(line):
        observed.update(line)
        try:
            packets.append(parse_json(line))
        except ValueError as error:
            raise ConnectorError(f"trame SCADA {len(packets) + 1} : {error}") from error

    with path.open("rb") as stream:
        source_sha256 = hashlib.file_digest(stream, "sha256").hexdigest()
        stream.seek(0)
        for line in stream:
            receive(line)
            if len(packets) == cut:
                cursor = stream.tell()
                break
        else:
            if cut is not None:
                raise ConnectorError("coupure prévue au-delà des trames disponibles")
            if observed.hexdigest() != source_sha256:
                raise ConnectorError("flux SCADA modifié en cours de lecture")
            return packets

    disconnected_at = monotonic_ns()
    transport_events.append({"kind": "disconnected", "after_packets": cut})
    checkpoint_path = output / "transport-checkpoint.json"
    write_new(checkpoint_path, encoded({
        "next_sequence": cut + 1,
        "byte_offset": cursor,
        "prefix_sha256": observed.hexdigest(),
        "source_sha256": source_sha256,
    }))

    checkpoint = read_object(checkpoint_path)
    with path.open("rb") as stream:
        prefix = stream.read(checkpoint["byte_offset"])
        observed = hashlib.sha256(prefix)
        if (len(prefix) != checkpoint["byte_offset"]
                or observed.hexdigest() != checkpoint["prefix_sha256"]
                or checkpoint["next_sequence"] != len(packets) + 1):
            raise ConnectorError("préfixe SCADA incohérent lors de la reprise")
        if not (line := stream.readline()):
            raise ConnectorError("coupure SCADA sans trame restante")
        receive(line)
        recovery_us = (monotonic_ns() - disconnected_at) // 1000
        for line in stream:
            receive(line)
        if observed.hexdigest() != checkpoint["source_sha256"]:
            raise ConnectorError("flux SCADA modifié lors de la reprise")
    transport_events.append({
        "kind": "resumed", "after_packets": cut, "simulated_outage_ms": outage,
        "local_recovery_us": recovery_us,
    })
    return packets


def read_packets(args, events):
    if args.disconnect_after is not None:
        if args.transport != "scada-sim" or args.disconnect_after <= 0:
            raise ConnectorError("coupure positive disponible uniquement avec scada-sim")
    if args.outage_ms is not None and (args.disconnect_after is None or args.outage_ms < 0):
        raise ConnectorError("durée de coupure positive ou nulle avec --disconnect-after requise")
    path = regular_file(args.input)
    if args.transport == "historian":
        return historian_packets(path)
    if args.transport == "sqlite":
        return sqlite_packets(path)
    return scada_packets(path, args.output, args.disconnect_after, args.outage_ms or 0, events)


def d01_events(packets, mapping):
    if not packets:
        raise ConnectorError("aucun paquet à rejouer")
    events = []
    for index, packet in enumerate(packets, start=1):
        try:
            if (not isinstance(packet, dict) or not PACKET_FIELDS <= packet.keys()
                    or packet.keys() - (PACKET_FIELDS | PACKET_OPTIONAL)):
                raise ConnectorError("champs du paquet invalides")
            point_id = packet["point"]
            if not isinstance(point_id, str) or point_id not in mapping:
                raise ConnectorError(f"point inconnu : {point_id}")
            point = mapping[point_id]
            if packet["unit"] != point["input_unit"]:
                raise ConnectorError(f"unité attendue pour {point_id} : {point['input_unit']}")
            event = {key: value for key, value in packet.items() if key not in ("point", "unit")}
            events.append(dict(event, sensor=point["sensor"]["id"]))
        except ConnectorError as error:
            raise ConnectorError(f"paquet {index} : {error}") from error
    return events


def replay(archive, binary, decision):
    result = subprocess.run(
        [str(regular_file(binary)), str(decision)], input=archive,
        capture_output=True, check=False,
    )
    if result.returncode:
        reason = result.stderr.decode(errors="replace").strip()
        raise ConnectorError(f"rejeu D01 refusé : {reason or result.returncode}")
    return encoded(parse_json(result.stdout))


def decision_freshness(snapshot, mapping):
    statuses = {}
    for sensor, latest in snapshot["latest"].items():
        limit = mapping[sensor]["max_age_ms"]
        if latest is None:
            statuses[sensor] = {
                "state": "no_data", "age_ms": None, "max_age_ms": limit,
                "quality": None, "is_stale": None,
            }
            continue
        age = snapshot["utc_ms"] - latest["measured_utc_ms"]
        quality = latest["quality"]
        state = "unavailable"
        if quality in ("good", "suspect"):
            state = "stale" if age > limit else "fresh"
        statuses[sensor] = {
            "state": state, "age_ms": age, "max_age_ms": limit,
            "quality": quality, "is_stale": age > limit,
        }
    return statuses


def audit_evidence(report, events, by_sensor):
    units = {
        sensor: {
            "input": point["input_unit"],
            "d01": point["sensor"]["unit"],
            "canonical": report["canonical_units"][sensor],
        }
        for sensor, point in by_sensor.items()
    }
    packets = []
    for sequence, event in enumerate(events, start=1):
        sensor = event["sensor"]
        age = event["received_utc_ms"] - event["measured_utc_ms"]
        packets.append({
            "sequence": sequence, "event_id": event["id"], "sensor": sensor,
            "input_unit": units[sensor]["input"], "canonical_unit": units[sensor]["canonical"],
            "quality": event["quality"], "arrival_age_ms": age,
            "late_on_arrival": age > by_sensor[sensor]["max_age_ms"],
        })
    return {
        "units": units, "packets": packets,
        "quality_counts": dict(Counter(event["quality"] for event in events)),
        "decision_freshness": decision_freshness(report["decision"], by_sensor),
    }


def ingest(args):
    identity = authorize(args)
    args.output.mkdir(mode=0o700)
    transport_events = []
    journal = {
        "schema_version": JOURNAL_SCHEMA, "authorization": identity,
        "transport": args.transport, "transport_events": transport_events, "state": "incomplete",
    }
    try:
        mapping_bytes = regular_file(args.mapping).read_bytes()
        metadata, mapping = load_mapping(mapping_bytes)
        events = d01_events(read_packets(args, transport_events), mapping)
        by_sensor = {point["sensor"]["id"]: point for point in mapping.values()}
        archive = encoded(dict(metadata, sensors=[p["sensor"] for p in mapping.values()],
                               events=events))
        report = replay(archive, args.replay_bin, args.decision_ms)
        journal.update(audit_evidence(parse_json(report), events, by_sensor))
        context = encoded({"schema_version": CONTEXT_SCHEMA, "authorization": identity,
                           "mapping_sha256": sha256(mapping_bytes)})
        write_new(args.output / "observations.json", archive)
        write_new(args.output / "replay.json", report)
        write_new(args.output / "mapping.json", mapping_bytes)
        write_new(args.output / "ingest-context.json", context)
        complete = dict(journal, state="complete", observations_sha256=sha256(archive),
                        replay_sha256=sha256(report), ingest_context_sha256=sha256(context))
        receipt = attest(args, identity, sha256(encoded(complete)))
        journal.update(complete, attestation=receipt)
    except (OSError, sqlite3.Error, ValueError) as error:
        journal.update(state="failed", error=str(error))
        raise
    finally:
        write_new(args.output / "journal.json", encoded(journal))


def read_completed_run(directory):
    journal_bytes = regular_file(directory / "journal.json").read_bytes()
    journal = json_object(journal_bytes, "journal D07")
    if journal.get("schema_version") != JOURNAL_SCHEMA or journal.get("state") != "complete":
        raise ConnectorError("rejeu D07 v3 attesté requis")
    identity = access_identity(journal.get("authorization"))
    products = {}
    for name in ("observations", "replay", "ingest-context"):
        raw = regular_file(directory / f"{name}.json").read_bytes()
        if journal.get(f"{name.replace('-', '_')}_sha256") != sha256(raw):
            raise ConnectorError(f"empreinte du rejeu D07 invalide ({name})")
        products[name] = json_object(raw, name)
    context = products["ingest-context"]
    if (set(context) != {"schema_version", "authorization", "mapping_sha256"}
            or context["schema_version"] != CONTEXT_SCHEMA
            or access_identity(context["authorization"]) != identity):
        raise ConnectorError("contexte d’autorisation d’ingestion D07 non concordant")
    mapping_bytes = regular_file(directory / "mapping.json").read_bytes()
    if context["mapping_sha256"] != sha256(mapping_bytes):
        raise ConnectorError("empreinte de la correspondance D07 invalide")
    metadata, mapping = load_mapping(mapping_bytes)
    by_sensor = {point["sensor"]["id"]: point for point in mapping.values()}
    observations = products["observations"]
    if ({key: value for key, value in observations.items() if key not in ("sensors", "events")} != metadata
            or observations.get("sensors") != [point["sensor"] for point in mapping.values()]):
        raise ConnectorError("observations et correspondance D07 non concordantes")

    result = products["replay"]
    try:
        decision = result["decision"]
        if (result.get("schema_version") != "gazflow-d07-replay/v1"
                or result.get("continuous_equals_resumed") is not True
                or type(decision["utc_ms"]) is not int or not isinstance(decision["latest"], dict)
                or set(decision["latest"]) != set(by_sensor)):
            raise ConnectorError("décision du rejeu D07 incompatible avec la correspondance")
        for latest in decision["latest"].values():
            if latest is not None and (type(latest["measured_utc_ms"]) is not int
                    or type(latest["received_utc_ms"]) is not int
                    or not latest["measured_utc_ms"] <= latest["received_utc_ms"] <= decision["utc_ms"]):
                raise ConnectorError("le rejeu D07 contient une lecture future ou mal datée à la décision")
        freshness = decision_freshness(decision, by_sensor)
    except (KeyError, TypeError) as error:
        raise ConnectorError("décision du rejeu D07 invalide") from error
    if encoded(journal.get("decision_freshness")) != encoded(freshness):
        raise ConnectorError("fraîcheur du journal D07 différente de la décision rejouée")
    manifest = {key: value for key, value in journal.items() if key != "attestation"}
    verify_attestation(journal.get("attestation"), identity, sha256(encoded(manifest)))
    return CompletedRun(journal, sha256(journal_bytes), result, freshness)


def publish(args):
    identity = authorize(args)
    completed = read_completed_run(args.run)
    journal = completed.journal
    decision = completed.report["decision"]
    payload = {
        "schema_version": "gazflow-d07-collector/v3", "status": "unapproved",
        "ingest_authorization": journal["authorization"], "ingest_journal_sha256": completed.journal_sha256,
        "ingest_attestation": journal["attestation"],
        "authorization": identity, "observations_sha256": journal["observations_sha256"],
        "replay_sha256": journal["replay_sha256"],
        "decision_utc_ms": decision["utc_ms"],
        "latest": decision["latest"], "decision_freshness": completed.freshness,
    }
    receipt = attest(args, identity, sha256(encoded(payload)), journal["attestation"])
    args.collector.mkdir(mode=0o700)
    write_new(args.collector / "results.json", encoded(dict(payload, attestation=receipt)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    intake = commands.add_parser("ingest", help="rejouer une source locale en lecture seule")
    intake.add_argument("--transport", choices=("historian", "sqlite", "scada-sim"), required=True)
    intake.add_argument("--input", type=Path, required=True)
    intake.add_argument("--mapping", type=Path, required=True)
    intake.add_argument("--decision-ms", type=int, required=True)
    intake.add_argument("--replay-bin", type=Path, required=True)
    intake.add_argument("--output", type=Path, required=True)
    intake.add_argument("--disconnect-after", type=int)
    intake.add_argument("--outage-ms", type=int)
    intake.set_defaults(action=ingest)
    collector = commands.add_parser("publish", help="publier un rejeu D07 achevé vers un dossier neuf")
    collector.add_argument("--run", type=Path, required=True)
    collector.add_argument("--collector", type=Path, required=True)
    collector.set_defaults(action=publish)
    for operation in (intake, collector):
        operation.add_argument("--access-url", required=True, help="adresse HTTP en boucle locale de D06")
        operation.add_argument("--token-file", type=Path, required=True, help="fichier du jeton D06")
    args = parser.parse_args()
    try:
        args.action(args)
    except (OSError, sqlite3.Error, ValueError) as error:
        print(f"D07 : {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
