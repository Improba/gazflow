"""Conduit ou rejoue une séance de formation locale à partir du rejeu D01."""

import argparse
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SCENARIO = "gazflow-formation-scenario/v1"
SESSION = "gazflow-formation-session/v1"
INSTRUCTEUR = "instructeur"
STAGIAIRE = "stagiaire"
OPERATIONS = {
    "avance": (INSTRUCTEUR, {"duree_ms"}),
    "pause": (INSTRUCTEUR, set()),
    "reprendre": (INSTRUCTEUR, set()),
    "terminer": (INSTRUCTEUR, set()),
    "acquitter": (STAGIAIRE, set()),
    "limiter": (STAGIAIRE, {"limite_kg_s"}),
}


class FormationError(ValueError):
    """Séance ou archive invalide."""


def parse(data):
    def object_pairs(pairs):
        value = dict(pairs)
        if len(pairs) != len(value):
            raise FormationError("clé JSON répétée")
        return value

    def reject_constant(value):
        raise FormationError(f"valeur JSON invalide ({value})")

    return json.loads(data, object_pairs_hook=object_pairs, parse_constant=reject_constant)


def encode(value):
    return (json.dumps(value, ensure_ascii=False, allow_nan=False, sort_keys=True) + "\n").encode()


def check_scenario(scenario, network):
    if not isinstance(scenario, dict) or scenario.get("schema_version") != SCENARIO:
        raise FormationError("version du scénario invalide")
    topology = scenario["network"]
    if sha256(network.read_bytes()).hexdigest() != topology["sha256"]:
        raise FormationError("empreinte du réseau différente du scénario")
    participants = scenario["participants"]
    if (not isinstance(participants, dict) or len(participants) != 2
            or sorted(participants.values()) != [INSTRUCTEUR, STAGIAIRE]
            or any(not identity.strip() for identity in participants)):
        raise FormationError("un instructeur et un stagiaire distincts sont requis")
    archive = scenario["observations"]
    sensor = next((sensor for sensor in archive["sensors"] if sensor["id"] == scenario["sensor"]), None)
    if not sensor or sensor["location"] != topology["node"]:
        raise FormationError("le point observé ne correspond pas au réseau du scénario")
    numerator, denominator = scenario["rate"]
    if type(numerator) is not int or type(denominator) is not int or not numerator > denominator > 0:
        raise FormationError("vitesse d’exercice rationnelle et accélérée requise")
    pressure, limit = scenario["alarm_below_pa_abs"], scenario["initial_limit_kg_s"]
    target = scenario["criteria"]["limiter"]["limit_kg_s"]
    if (type(pressure) not in (int, float) or not isfinite(pressure) or pressure <= 0
            or type(limit) is not int or type(target) is not int or not 1 <= target < limit):
        raise FormationError("seuil de pression ou limites de l’exercice invalides")
    for action in ("acquitter", "limiter"):
        first, last = scenario["criteria"][action]["window_ms"]
        if (type(first) is not int or type(last) is not int
                or not 0 <= first <= last <= archive["replay_end_utc_ms"] - archive["window_start_utc_ms"]):
            raise FormationError("fenêtre de notation hors séance")


class ReplayD01:
    """Interroge le pont Rust avec les seules observations D01 et un instant UTC."""

    def __init__(self, binary, archive, sensor):
        self.binary = binary.resolve(strict=True)
        self.archive = encode(archive)
        self.sensor = sensor

    def __call__(self, utc_ms):
        result = subprocess.run([str(self.binary), str(utc_ms)], input=self.archive,
                                capture_output=True, check=False, timeout=10)
        if result.returncode:
            raise FormationError(f"rejeu D01 refusé ({result.stderr.decode(errors='replace').strip()})")
        report = parse(result.stdout)
        decision = report["decision"]
        if (report["schema_version"] != "gazflow-d07-replay/v1" or decision["utc_ms"] != utc_ms
                or report["canonical_units"][self.sensor] != "pa_abs"
                or report["continuous_equals_resumed"] is not True):
            raise FormationError("résultat D01 incompatible avec la séance")
        pressure = decision["latest"][self.sensor]
        if pressure is not None and pressure["received_utc_ms"] > utc_ms:
            raise FormationError("mesure D01 postérieure à la décision")
        return pressure


class Session:
    def __init__(self, scenario, observe):
        self.scenario = scenario
        self.observe = observe
        self.start = scenario["observations"]["window_start_utc_ms"]
        self.end = scenario["observations"]["replay_end_utc_ms"]
        self.utc = self.start
        self.remainder = 0
        self.paused = False
        self.closed = False
        self.pressure = observe(self.utc)
        self.limit = scenario["initial_limit_kg_s"]
        self.decisions = {}
        self.journal = []
        self.initial_state = self.state()

    def state(self):
        observed = self.pressure and self.pressure["quality"] in ("good", "suspect")
        return {"utc_ms": self.utc, "remainder": self.remainder, "paused": self.paused,
                "closed": self.closed, "pressure": self.pressure,
                "alert": bool(observed and self.pressure["value"] < self.scenario["alarm_below_pa_abs"]),
                "acknowledged": "acquitter" in self.decisions, "limit_kg_s": self.limit}

    def execute(self, command):
        if not isinstance(command, dict):
            return "commande JSON invalide"
        operation, actor = command.get("action"), command.get("acteur")
        if not isinstance(operation, str) or operation not in OPERATIONS:
            return "action inconnue"
        required_role, fields = OPERATIONS[operation]
        if not isinstance(actor, str) or self.scenario["participants"].get(actor) != required_role:
            return "rôle non habilité"
        if set(command) != {"action", "acteur", *fields}:
            return "champs de commande invalides"

        if operation == "avance":
            elapsed = command["duree_ms"]
            if type(elapsed) is not int or elapsed < 1:
                return "durée entière positive requise"
            if not self.paused:
                numerator, denominator = self.scenario["rate"]
                step, remainder = divmod(elapsed * numerator + self.remainder, denominator)
                utc = min(self.utc + step, self.end)
                if utc != self.utc:
                    self.pressure = self.observe(utc)
                self.utc = utc
                self.remainder = remainder if utc < self.end else 0
        elif operation == "pause":
            if self.paused:
                return "séance déjà en pause"
            self.paused = True
        elif operation == "reprendre":
            if not self.paused:
                return "séance active"
            self.paused = False
        elif operation == "terminer":
            if self.utc != self.end or self.paused:
                return "fin active de la fenêtre requise"
            self.closed = True
        else:
            return self.trainee_action(operation, command)
        return None

    def trainee_action(self, operation, command):
        if self.paused:
            return "séance en pause"
        if operation in self.decisions:
            return "décision déjà consignée"
        if operation == "acquitter":
            if not self.state()["alert"]:
                return "aucune alerte visible à acquitter"
            self.decisions[operation] = {"utc_ms": self.utc, "measurement_id": self.pressure["event_id"]}
        else:
            value = command["limite_kg_s"]
            if "acquitter" not in self.decisions:
                return "acquittement préalable requis"
            if type(value) is not int or not 1 <= value <= self.scenario["initial_limit_kg_s"]:
                return "limite entière hors plage de l’exercice"
            self.limit = value
            self.decisions[operation] = {"utc_ms": self.utc, "limit_kg_s": value}
        return None

    def apply(self, command):
        if self.closed:
            raise FormationError("commande après clôture")
        before = self.utc
        reason = self.execute(command)
        entry = {"sequence": len(self.journal) + 1, "command": command, "previous_utc_ms": before,
                 "status": "refusé" if reason else "accepté", "reason": reason, "state": self.state()}
        self.journal.append(entry)
        return entry

    def report(self):
        if not self.closed:
            raise FormationError("clôture par l’instructeur requise pour le débriefing")
        criteria = {}
        for action in ("acquitter", "limiter"):
            expected = self.scenario["criteria"][action]
            first, last = expected["window_ms"]
            decision = self.decisions.get(action)
            elapsed = decision["utc_ms"] - self.start if decision else None
            timely = elapsed is not None and first <= elapsed <= last
            correct_value = action != "limiter" or (decision and decision["limit_kg_s"] == expected["limit_kg_s"])
            criteria[action] = {"attendus": expected, "decision": decision,
                                "elapsed_ms": elapsed, "point": int(bool(timely and correct_value))}
        return {"schema_version": SESSION, "scenario": self.scenario,
                "scenario_sha256": sha256(encode(self.scenario)).hexdigest(),
                "initial_state": self.initial_state, "journal": self.journal,
                "debriefing": {"criteria": criteria, "score": sum(item["point"] for item in criteria.values()),
                               "maximum": len(criteria), "final_state": self.state()}}


def prepare(scenario, network, binary):
    check_scenario(scenario, network)
    return Session(scenario, ReplayD01(binary, scenario["observations"], scenario["sensor"]))


def simulate(session, lines, console=False):
    if console:
        print(encode(session.initial_state).decode(), end="", flush=True)
    for line in lines:
        if line.strip():
            entry = session.apply(parse(line))
            if console:
                print(encode(entry).decode(), end="", flush=True)
                if session.closed:
                    break
    return session.report()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    run = commands.add_parser("jouer", help="jouer des décisions JSON par ligne ou saisir au clavier")
    run.add_argument("--scenario", type=Path, default=HERE / "scenario.json")
    run.add_argument("--actions", type=Path)
    run.add_argument("--archive", type=Path, required=True)
    replay = commands.add_parser("rejouer", help="rejouer exactement les décisions archivées")
    replay.add_argument("--archive", type=Path, required=True)
    for command in (run, replay):
        command.add_argument("--network", type=Path, required=True, help="fichier .net GasLib-11 local")
        command.add_argument("--replay-bin", type=Path, required=True, help="pont Rust replay_d07")
    args = parser.parse_args()
    try:
        if args.command == "rejouer":
            stored = args.archive.read_bytes()
            record = parse(stored)
            session = prepare(record["scenario"], args.network, args.replay_bin)
            for entry in record["journal"]:
                session.apply(entry["command"])
            if encode(session.report()) != stored:
                raise FormationError("archive différente du rejeu reconstruit")
        else:
            session = prepare(parse(args.scenario.read_bytes()), args.network, args.replay_bin)
            if args.actions:
                with args.actions.open(encoding="utf-8") as actions:
                    report = simulate(session, actions)
            else:
                report = simulate(session, sys.stdin, console=True)
            with args.archive.open("xb") as output:
                output.write(encode(report))
        print(encode(session.report()["debriefing"]).decode(), end="")
    except (OSError, ValueError, KeyError, TypeError, OverflowError, subprocess.SubprocessError) as error:
        print(f"Formation E01 : {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
