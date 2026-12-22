#!/usr/bin/env python3
"""Reprise GFS2 depuis une copie, les entrées et les actions transférées."""

import argparse
from contextlib import closing, contextmanager
import fcntl
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "reprise49"))
import journal

FIN = "fin.json"
REPERE = "repere.json"
SCHEMA_FIN = "gazflow-fin-transfert-gfs2/v1"


def nombre_actions(requete):
    contenu = json.loads(requete.read_bytes())
    journal.exige(isinstance(contenu, dict) and isinstance(contenu.get("actions"), list),
                   "actions de la requête absentes")
    nombre = len(contenu["actions"])
    journal.exige(0 < nombre <= journal.MAX_ACTIONS, "nombre d'actions hors limites GFS2")
    return nombre


def publier(base, depot, empreinte):
    cible = depot / (empreinte + ".sqlite")
    journal.synchroniser(base)
    if os.path.lexists(cible):
        journal.exige(journal.empreinte(cible) == empreinte, "fichier de dépôt altéré")
    else:
        base.rename(cible)
    journal.synchroniser(cible)
    journal.synchroniser(depot)


def lire_fin(path, repere, actions_max):
    with journal.lecture(path) as stream:
        data = stream.read(4097)
    journal.exige(len(data) <= 4096, "marque de fin trop volumineuse")
    fin = json.loads(data)
    empreintes = {"repere_sha256", "suite_sha256", "tete_sha256"}
    journal.exige(
        isinstance(fin, dict) and set(fin) == {"schema", "actions", *empreintes}
        and fin["schema"] == SCHEMA_FIN and type(fin["actions"]) is int
        and all(isinstance(fin[k], str) and re.fullmatch(r"[a-f0-9]{64}", fin[k])
                for k in empreintes),
        "format de marque de fin invalide",
    )
    journal.exige(fin["repere_sha256"] == journal.empreinte(repere),
                   "marque de fin pour une autre sauvegarde")
    journal.exige(fin["actions"] == actions_max, "série annoncée incomplète")
    return fin


@contextmanager
def capture(requete, source):
    with journal.espace_temporaire(Path("/tmp")) as copie:
        journal.copier(requete, copie / journal.REQUEST, journal.MAX_REQUEST_BYTES)
        journal.instantane(source, copie / journal.JOURNAL)
        yield copie


def sauvegarder(requete, source, depot, controle, binaire):
    journal.verifier_separation(requete, source, depot, controle)
    with journal.verrou(controle / ".transfert.lock", fcntl.LOCK_EX):
        journal.exige(not os.path.lexists(controle / REPERE)
                       and not os.path.lexists(controle / FIN), "contrôle déjà initialisé")
        with capture(requete, source) as copie, journal.espace_temporaire(depot) as temp:
            repere = journal.examiner(copie, binaire)
            journal.copier(copie / journal.JOURNAL, temp / journal.JOURNAL)
            publier(temp / journal.JOURNAL, depot, repere["journal_sha256"])
            journal.publier_repere(controle / REPERE, repere)
    return repere


def exporter(requete, source, suite, controle, binaire):
    journal.verifier_separation(requete, source, suite, controle)
    with journal.verrou(controle / ".transfert.lock", fcntl.LOCK_EX):
        repere_path = controle / REPERE
        repere = journal.lire_repere(repere_path)
        with capture(requete, source) as copie:
            fin = journal.examiner(copie, binaire, repere)
            journal.exige(fin["actions"] == nombre_actions(copie / journal.REQUEST),
                           "série source incomplète")
            with journal.espace_temporaire(suite) as temp:
                fragment = temp / "suite.sqlite"
                with closing(journal.connexion_ro(copie / journal.JOURNAL)) as entree, \
                        closing(sqlite3.connect(fragment)) as sortie, sortie:
                    sortie.execute(
                        "CREATE TABLE events(seq INTEGER PRIMARY KEY, report BLOB NOT NULL) STRICT"
                    )
                    sortie.executemany("INSERT INTO events VALUES(?, ?)", entree.execute(
                        "SELECT seq, report FROM events WHERE seq >= ? ORDER BY seq", (repere["actions"],)
                    ))
                marque = {
                    "schema": SCHEMA_FIN, "actions": fin["actions"], "tete_sha256": fin["tete_sha256"],
                    "repere_sha256": journal.empreinte(repere_path),
                    "suite_sha256": journal.empreinte(fragment),
                }
                if os.path.lexists(controle / FIN):
                    journal.exige(lire_fin(controle / FIN, repere_path, fin["actions"]) == marque,
                                   "marque de fin déjà publiée pour une autre suite")
                publier(fragment, suite, marque["suite_sha256"])
                journal.publier_repere(controle / FIN, marque)
    return marque


def integrer(fragment, base, repere, fin):
    with closing(journal.connexion_ro(fragment)) as entree, \
            closing(sqlite3.connect(base)) as cible, cible:
        entree.execute("PRAGMA trusted_schema = OFF")
        cible.execute("PRAGMA trusted_schema = OFF")
        journal.exige(entree.execute("PRAGMA journal_mode").fetchone() == ("delete",)
                       and entree.execute("PRAGMA integrity_check").fetchall() == [("ok",)],
                       "fragment SQLite invalide")
        suivant = repere["actions"]
        for seq, rapport in entree.execute("SELECT seq, report FROM events ORDER BY seq"):
            journal.exige(seq == suivant and seq < fin["actions"] and isinstance(rapport, bytes),
                           "suite non contiguë ou rapport invalide")
            cible.execute("INSERT INTO events VALUES(?, ?)", (seq, rapport))
            suivant += 1
        journal.exige(suivant == fin["actions"], "suite tronquée")
        cible.execute("UPDATE shift SET n=?, head=? WHERE id=1",
                      (fin["actions"], fin["tete_sha256"]))


def basculer(requete, depot, suite, controle, cible, binaire):
    journal.verifier_separation(requete, depot, suite, controle, cible)
    repere_path = controle / REPERE
    with journal.verrou(cible.parent / f".{cible.name}.lock", fcntl.LOCK_EX):
        journal.exige(not os.path.lexists(cible), "la cible existe déjà")
        repere = journal.lire_repere(repere_path)
        with journal.espace_temporaire(cible.parent) as temp:
            copie = temp / "journal"
            copie.mkdir(mode=0o700)
            journal.copier(requete, copie / journal.REQUEST, journal.MAX_REQUEST_BYTES)
            fin = lire_fin(controle / FIN, repere_path, nombre_actions(copie / journal.REQUEST))
            journal.exige(repere["actions"] <= fin["actions"], "marque antérieure au repère")
            base = copie / journal.JOURNAL
            journal.copier(depot / (repere["journal_sha256"] + ".sqlite"), base)
            journal.verifier_fichiers(copie, repere)
            fragment = temp / "suite.sqlite"
            journal.copier(suite / (fin["suite_sha256"] + ".sqlite"), fragment)
            journal.exige(journal.empreinte(fragment) == fin["suite_sha256"], "fragment altéré")
            integrer(fragment, base, repere, fin)
            resultat = journal.examiner(copie, binaire, repere)
            journal.exige(resultat["tete_sha256"] == fin["tete_sha256"],
                           "tête différente de la marque de fin")
            journal.synchroniser_copie(copie)
            copie.rename(cible)
            journal.synchroniser(cible.parent)
    return {"actions_du_repere": repere["actions"], "actions_transferees": fin["actions"] - repere["actions"],
            "tete_sha256": fin["tete_sha256"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commandes = parser.add_subparsers(dest="commande", required=True)
    for nom in ("sauvegarder", "exporter", "basculer"):
        commande = commandes.add_parser(nom)
        commande.add_argument("requete", type=Path)
        commande.add_argument("--controle", required=True, type=Path)
        commande.add_argument("--binaire", required=True, type=Path)
        if nom != "basculer":
            commande.add_argument("source", type=Path)
        if nom != "exporter":
            commande.add_argument("--depot", required=True, type=Path)
        if nom != "sauvegarder":
            commande.add_argument("--suite", required=True, type=Path)
        if nom == "basculer":
            commande.add_argument("cible", type=Path)
    args = vars(parser.parse_args())
    action = args.pop("commande")
    try:
        resultat = {"sauvegarder": sauvegarder, "exporter": exporter, "basculer": basculer}[action](**args)
    except (journal.Refus, OSError, sqlite3.Error, subprocess.TimeoutExpired, ValueError, KeyError) as error:
        print(f"Opération refusée : {error}", file=sys.stderr)
        return 1
    print(json.dumps(resultat, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
