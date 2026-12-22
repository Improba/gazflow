#!/usr/bin/env python3
"""Reprise progressive GFS2 avec acquittement après persistance distante."""

import argparse
from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import sqlite3
import stat
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "reprise49"))
import journal

ETAT = "etat.json"
SCHEMA = "gazflow-continuite-gfs2/v1"
SITES = ("primaire", "secours")


@contextmanager
def magasin(distant, travail):
    journal.verifier_separation(distant, travail)
    journal.exige(stat.S_ISDIR(distant.lstat().st_mode), "volume distant requis")
    with journal.verrou(distant / ".continuite.lock", fcntl.LOCK_EX):
        yield


def lire_etat(distant):
    path = distant / ETAT
    with journal.lecture(path) as stream:
        contenu = stream.read(4097)
    journal.exige(len(contenu) <= 4096, "état distant trop volumineux")
    etat = json.loads(contenu)
    journal.exige(
        isinstance(etat, dict) and set(etat) == {"schema", "site", "repere"}
        and etat["schema"] == SCHEMA and etat["site"] in SITES,
        "état distant invalide",
    )
    journal.verifier_repere(etat["repere"])
    return etat


def reponse(etat, lecture):
    repere = etat["repere"]
    cycles = lecture["cycles"]
    attente = lecture["pending_acknowledgements"]
    recus = lecture["receipts"]
    journal.exige(
        lecture["input_sha256"] == repere["requete_sha256"]
        and lecture["head_sha256"] == repere["tete_sha256"]
        and lecture["committed_actions"] == repere["actions"]
        and 0 <= attente <= cycles and cycles - attente <= len(recus) <= cycles,
        "résultat du moteur incompatible avec le repère",
    )
    return {
        "site_actif": etat["site"],
        "actions_durables": repere["actions"],
        "tete_sha256": repere["tete_sha256"],
        "requete_sha256": repere["requete_sha256"],
        "recus_durables": recus,
        "acquittements_durables": cycles - attente,
        "acquittements_en_attente": attente,
        "serie_complete": lecture["schedule_complete"],
    }


def copier_copie(source, cible):
    journal.exige(stat.S_ISDIR(source.lstat().st_mode), "emplacement de copie invalide")
    journal.copier(source / journal.REQUEST, cible / journal.REQUEST, journal.MAX_REQUEST_BYTES)
    journal.copier(source / journal.JOURNAL, cible / journal.JOURNAL)


def charger(distant, etat, copie, binaire):
    repere = etat["repere"]
    source = distant / repere["journal_sha256"]
    copier_copie(source, copie)
    journal.verifier_fichiers(copie, repere)
    _, _, _, evenements, _ = journal.calculer_metadonnees(copie / journal.JOURNAL, None)
    journal.exige(evenements == repere["evenements_sha256"], "événements différents du repère")
    lecture = journal.lancer_moteur(binaire, copie, repere["actions"])
    journal.exige(lecture["restored_actions"] == repere["actions"], "copie distante incomplète")
    resultat = reponse(etat, lecture)
    # Une tentative précédente a pu s'arrêter entre le renommage et le fsync.
    # Revalider et synchroniser le repère avant de renvoyer un accusé.
    journal.synchroniser(distant / ETAT)
    journal.synchroniser(distant)
    return resultat


def publier(distant, copie, etat):
    repere = etat["repere"]
    destination = distant / repere["journal_sha256"]
    with journal.espace_temporaire(distant) as transfert:
        copier_copie(copie, transfert)
        journal.verifier_fichiers(transfert, repere)
        journal.synchroniser_copie(transfert)
        if os.path.lexists(destination):
            journal.exige(stat.S_ISDIR(destination.lstat().st_mode), "emplacement de copie invalide")
            journal.verifier_fichiers(destination, repere)
            journal.synchroniser_copie(destination)
        else:
            transfert.rename(destination)
        journal.synchroniser(distant)
        journal.publier_repere(distant / ETAT, etat)


def initialiser(distant, travail, binaire, requete):
    journal.verifier_separation(distant, requete)
    with magasin(distant, travail), journal.espace_temporaire(travail) as copie:
        journal.exige(not os.path.lexists(distant / ETAT), "volume distant déjà initialisé")
        # Le verrou survit aux tentatives interrompues. Tout autre contenu
        # interdit une réinitialisation accidentelle après perte du repère.
        journal.exige(
            all(path.name == ".continuite.lock" for path in distant.iterdir()),
            "volume distant non vide, rétablir son état de confiance",
        )
        journal.copier(requete, copie / journal.REQUEST, journal.MAX_REQUEST_BYTES)
        execution = journal.lancer_moteur(binaire, copie, 0)
        etat = {"schema": SCHEMA, "site": SITES[0], "repere": journal.examiner(copie, binaire)}
        resultat = reponse(etat, execution)
        publier(distant, copie, etat)
        return resultat


def avancer(distant, travail, binaire, site, actions):
    with magasin(distant, travail), journal.espace_temporaire(travail) as copie:
        etat = lire_etat(distant)
        journal.exige(site == etat["site"], "site producteur retiré ou inactif")
        precedent = etat["repere"]
        n = precedent["actions"]
        journal.exige(n <= actions <= journal.MAX_ACTIONS, "nombre d'actions antérieur ou hors limites")
        resultat = charger(distant, etat, copie, binaire)
        if actions == n:
            return resultat
        execution = journal.lancer_moteur(binaire, copie, actions)
        journal.exige(execution["restored_actions"] == n, "préfixe de départ différent")
        etat["repere"] = journal.examiner(copie, binaire, precedent)
        journal.exige(etat["repere"]["actions"] == actions, "préfixe final différent")
        resultat = reponse(etat, execution)
        publier(distant, copie, etat)
        return resultat


def promouvoir(distant, travail, binaire):
    with magasin(distant, travail), journal.espace_temporaire(travail) as copie:
        etat = lire_etat(distant)
        resultat = charger(distant, etat, copie, binaire)
        if etat["site"] == SITES[0]:
            etat["site"] = SITES[1]
            journal.publier_repere(distant / ETAT, etat)
            resultat["site_actif"] = SITES[1]
        return resultat


def restaurer(distant, binaire, cible):
    journal.verifier_separation(distant, cible)
    verrou = cible.parent / f".{cible.name}.lock"
    with magasin(distant, cible), journal.verrou(verrou, fcntl.LOCK_EX):
        journal.exige(not os.path.lexists(cible), "la cible existe déjà")
        etat = lire_etat(distant)
        with journal.espace_temporaire(cible.parent) as temp:
            copie = temp / "releve"
            copie.mkdir(mode=0o700)
            resultat = charger(distant, etat, copie, binaire)
            journal.synchroniser_copie(copie)
            copie.rename(cible)
            journal.synchroniser(cible.parent)
    return resultat


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commandes = parser.add_subparsers(dest="commande", required=True)
    for action in (initialiser, avancer, promouvoir, restaurer):
        commande = commandes.add_parser(action.__name__)
        commande.set_defaults(action=action)
        commande.add_argument("--distant", required=True, type=Path)
        commande.add_argument("--binaire", required=True, type=Path)
        if action is restaurer:
            commande.add_argument("cible", type=Path)
        else:
            commande.add_argument("--travail", required=True, type=Path)
        if action is initialiser:
            commande.add_argument("requete", type=Path)
        if action is avancer:
            commande.add_argument("--site", required=True, choices=SITES)
            commande.add_argument("actions", type=int)
    args = vars(parser.parse_args())
    action = args.pop("action")
    del args["commande"]
    try:
        resultat = action(**args)
    except (journal.Refus, OSError, sqlite3.Error, subprocess.TimeoutExpired, ValueError, KeyError) as error:
        print(f"Opération refusée : {error}", file=sys.stderr)
        return 1
    print(json.dumps(resultat, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
