"""Conduit ou rejoue une séance de formation locale à partir du rejeu D01."""

import argparse
from datetime import datetime, timezone
from hashlib import sha256
import json
from math import isfinite
from pathlib import Path
import re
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
GUIDED_ROLES = {"1": INSTRUCTEUR, "2": STAGIAIRE}
ROLE_LABELS = {INSTRUCTEUR: "Instructeur", STAGIAIRE: "Stagiaire"}
GUIDED_ACTIONS = {
    INSTRUCTEUR: {"1": ("avance", "Avancer l’horloge"), "2": ("pause", "Mettre en pause"),
                  "3": ("reprendre", "Reprendre"), "4": ("terminer", "Clôturer et débriefer")},
    STAGIAIRE: {"1": ("acquitter", "Acquitter l’alerte"), "2": ("limiter", "Fixer la limite simulée")},
}
GUIDED_VALUES = {
    "avance": ("duree_ms", "Durée de l’impulsion en secondes (jusqu’à trois décimales)",
               re.compile(r"(-?)([0-9]+)(?:[,.]([0-9]{1,3}))?")),
    "limiter": ("limite_kg_s", "Limite de soutirage simulée en kg/s (nombre entier)",
                re.compile(r"-?[0-9]+")),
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


def seconds_text(milliseconds):
    whole, fractional = divmod(milliseconds, 1000)
    seconds = str(whole) if not fractional else f"{whole},{fractional:03d}".rstrip("0")
    return f"{seconds} s"


def state_lines(state, start):
    time = seconds_text(state["utc_ms"] - start)
    activity = "clôturée" if state["closed"] else "en pause" if state["paused"] else "en cours"
    measurement = state["pressure"]
    quality = {"good": "valide", "suspect": "suspecte"}.get(measurement["quality"]) if measurement else None
    if quality:
        value = f"{measurement['value'] / 100000:g}".replace(".", ",")
        pressure = f"{value} bar abs, mesure {quality}"
        alert = "active" if state["alert"] else "inactive"
    else:
        pressure = "mesure indisponible"
        alert = "indéterminée"
    acknowledgment = "consigné" if state["acknowledged"] else "non consigné"
    return (
        f"Temps virtuel {time} · Séance {activity}",
        f"Pression {pressure} · Alerte {alert} · Acquittement {acknowledgment}",
        f"Limite simulée {state['limit_kg_s']} kg/s",
    )


def show_state(session, output):
    state = session.state()
    print("", *state_lines(state, session.start), sep="\n", file=output)
    if state["utc_ms"] == session.end:
        print("Fin de la fenêtre atteinte. L’instructeur peut clôturer la séance active.", file=output)


def guide_input(source, output, prompt):
    print(f"{prompt} > ", end="", file=output, flush=True)
    value = source.readline()
    if not value:
        raise FormationError("entrée interrompue avant la clôture")
    return value.strip().lower()


def guide_value(action, source, output):
    field, prompt, pattern = GUIDED_VALUES[action]
    while True:
        value = guide_input(source, output, prompt)
        if value == "q":
            return None
        match = pattern.fullmatch(value)
        if match is None:
            print(f"Saisie invalide. {prompt}.", file=output)
            continue
        try:
            if action == "limiter":
                return {field: int(value)}
            sign, whole, fractional = match.groups()
            return {field: int(sign + whole + (fractional or "").ljust(3, "0"))}
        except ValueError:
            print("Saisie invalide. Le nombre ne peut pas être représenté.", file=output)


def show_debriefing(report, output):
    debriefing = report["debriefing"]
    print(f"\nDébriefing · score {debriefing['score']} / {debriefing['maximum']}", file=output)
    for action, label in (("acquitter", "Acquittement"), ("limiter", "Limite simulée")):
        criterion = debriefing["criteria"][action]
        elapsed = criterion["elapsed_ms"]
        decision = "Aucune décision consignée" if elapsed is None else f"Décision à {seconds_text(elapsed)}"
        print(f"{label} · {decision} · {criterion['point']} / 1", file=output)
    accepted = sum(entry["status"] == "accepté" for entry in report["journal"])
    refused = len(report["journal"]) - accepted
    print(f"Journal · {accepted} action(s) acceptée(s), {refused} refus", file=output)
    print(f"Limite finale {debriefing['final_state']['limit_kg_s']} kg/s", file=output)


def utc_text(milliseconds):
    seconds, fraction = divmod(milliseconds, 1000)
    try:
        dt = datetime.fromtimestamp(seconds, tz=timezone.utc).replace(microsecond=fraction * 1000)
        return dt.isoformat(timespec="milliseconds").replace("+00:00", "Z")
    except (ValueError, OverflowError, OSError):
        return f"{milliseconds} ms UTC"


def show_verified_journal(report, output):
    """Affiche les états reconstruits après la vérification du fichier."""
    scenario = report["scenario"]
    start = scenario["observations"]["window_start_utc_ms"]
    roles = scenario["participants"]
    labels = {action: label for actions in GUIDED_ACTIONS.values() for action, label in actions.values()}
    print(f"Journal vérifié · début virtuel {utc_text(start)}", file=output)
    print("État initial", file=output)
    print(*(f"  {text}" for text in state_lines(report["initial_state"], start)), sep="\n", file=output)
    for entry in report["journal"]:
        command = entry["command"] if isinstance(entry["command"], dict) else {}
        actor = command.get("acteur")
        role = roles.get(actor) if isinstance(actor, str) else None
        # A supplied identity must not add control characters to the console.
        identity = "".join(char if char.isprintable() else "?" for char in actor) if isinstance(actor, str) else "inconnu"
        operation = command.get("action")
        label = labels.get(operation, "Action inconnue") if isinstance(operation, str) else "Commande invalide"
        if operation == "limiter" and type(command.get("limite_kg_s")) is int:
            label += f" à {command['limite_kg_s']} kg/s"
        at = seconds_text(entry["previous_utc_ms"] - start)
        actor_label = f"{ROLE_LABELS[role]} ({identity})" if role else f"Acteur ({identity})"
        print(f"\n{entry['sequence']:02d} · {at} · {actor_label} · {label} · {entry['status']}", file=output)
        if entry["reason"]:
            print(f"  Motif du refus · {entry['reason']}", file=output)
        print(*(f"  {text}" for text in state_lines(entry["state"], start)), sep="\n", file=output)
    show_debriefing(report, output)


def guide(session, source, output):
    """Lit les choix de la console et soumet les actions au moteur de séance."""
    identities = {role: identity for identity, role in session.scenario["participants"].items()}
    role = None
    print("Formation GazFlow · séance simulée sur poste partagé", file=output)
    print("L’instructeur pilote l’horloge. Le stagiaire surveille la pression et prend les décisions simulées.", file=output)
    print("Tapez q pour quitter sans enregistrer la séance.", file=output)
    while not session.closed:
        show_state(session, output)
        if role is None:
            for key, option in GUIDED_ROLES.items():
                print(f"{key}  {ROLE_LABELS[option]} ({identities[option]})", file=output)
            choice = guide_input(source, output, "Choisir le rôle")
            if choice == "q":
                return None
            role = GUIDED_ROLES.get(choice)
            if role is None:
                print("Choix invalide. Sélectionnez 1 ou 2.", file=output)
            continue

        print(f"{ROLE_LABELS[role]} ({identities[role]})", file=output)
        actions = GUIDED_ACTIONS[role]
        for key, (_, label) in actions.items():
            print(f"{key}  {label}", file=output)
        print("0  Passer le poste à l’autre participant", file=output)
        choice = guide_input(source, output, "Action")
        if choice == "q":
            return None
        if choice == "0":
            role = None
            continue
        if choice not in actions:
            print("Choix invalide. Sélectionnez une action du rôle affiché.", file=output)
            continue

        action, _ = actions[choice]
        values = guide_value(action, source, output) if action in GUIDED_VALUES else {}
        if values is None:
            return None
        entry = session.apply({"acteur": identities[role], "action": action, **values})
        if entry["reason"]:
            print(f"Action refusée · {entry['reason']}", file=output)
        elif action == "avance" and entry["state"]["paused"]:
            print("Impulsion consignée. L’horloge reste en pause.", file=output)
        else:
            print("Action consignée.", file=output)

    report = session.report()
    show_debriefing(report, output)
    return report


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    run = commands.add_parser("jouer", help="jouer des décisions JSON par ligne ou saisir au clavier")
    run.add_argument("--actions", type=Path)
    guided = commands.add_parser("guider", help="conduire une séance à deux rôles sans saisir de JSON")
    for command in (run, guided):
        command.add_argument("--scenario", type=Path, default=HERE / "scenario.json")
    replay = commands.add_parser("rejouer", help="rejouer exactement les décisions archivées")
    replay.add_argument("--lisible", action="store_true", help="afficher le journal vérifié et le débriefing")
    for command in (run, guided, replay):
        command.add_argument("--archive", type=Path, required=True)
        command.add_argument("--network", type=Path, required=True, help="fichier .net GasLib-11 local")
        command.add_argument("--replay-bin", type=Path, required=True, help="pont Rust replay_d07")
    args = parser.parse_args(argv)
    try:
        if args.command == "rejouer":
            stored = args.archive.read_bytes()
            record = parse(stored)
            session = prepare(record["scenario"], args.network, args.replay_bin)
            for entry in record["journal"]:
                session.apply(entry["command"])
            report = session.report()
            if encode(report) != stored:
                raise FormationError("archive différente du rejeu reconstruit")
            if args.lisible:
                show_verified_journal(report, sys.stdout)
                return 0
        else:
            if args.command == "guider" and (args.archive.exists() or args.archive.is_symlink()):
                raise FormationError("le chemin d’archive existe déjà")
            session = prepare(parse(args.scenario.read_bytes()), args.network, args.replay_bin)
            if args.command == "guider":
                try:
                    report = guide(session, sys.stdin, sys.stdout)
                except KeyboardInterrupt:
                    print()
                    report = None
                if report is None:
                    print("Séance quittée sans archive.")
                    return 0
            elif args.actions:
                with args.actions.open(encoding="utf-8") as actions:
                    report = simulate(session, actions)
            else:
                report = simulate(session, sys.stdin, console=True)
            with args.archive.open("xb") as output:
                output.write(encode(report))
            if args.command == "guider":
                print(f"Archive enregistrée dans {args.archive}")
                print("Utiliser « rejouer --lisible » pour retrouver l’ordre des actions et les états vérifiés.")
                return 0
        print(encode(session.report()["debriefing"]).decode(), end="")
    except (OSError, ValueError, KeyError, TypeError, OverflowError, subprocess.SubprocessError) as error:
        print(f"Formation E01 : {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
