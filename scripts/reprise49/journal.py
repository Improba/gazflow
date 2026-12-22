#!/usr/bin/env python3
"""Sauvegarde et reprise d'un journal local GFS2 avec repère externe."""

import argparse
from contextlib import closing, contextmanager
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import tempfile
import time

SCHEMA = "gazflow-repere-gfs2/v1"
APPLICATION_ID = 0x47465332
SQLITE_LIMIT_SECONDS = 30
MAX_REQUEST_BYTES = 16 * 1024 * 1024
MAX_ACTIONS = 6000
REQUEST = "requete.json"
JOURNAL = "journal.sqlite"
DIGEST_FIELDS = ("requete_sha256", "journal_sha256", "tete_sha256", "evenements_sha256")


class Refus(RuntimeError):
    """Le repère ou le journal ne permet pas la reprise demandée."""


def exige(condition, message):
    if not condition:
        raise Refus(message)


def fichier(path):
    exige(stat.S_ISREG(path.lstat().st_mode), f"fichier ordinaire requis : {path}")


@contextmanager
def lecture(path):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as stream:
        exige(stat.S_ISREG(os.fstat(stream.fileno()).st_mode), f"fichier ordinaire requis : {path}")
        yield stream


def empreinte(path):
    with lecture(path) as stream:
        digest = hashlib.sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def copier(source, cible, limite=None):
    with lecture(source) as stream, cible.open("xb") as sortie:
        if limite is None:
            shutil.copyfileobj(stream, sortie)
        else:
            data = stream.read(limite + 1)
            exige(len(data) <= limite, "requête supérieure à 16 Mio")
            sortie.write(data)


def synchroniser(path):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


@contextmanager
def espace_temporaire(parent):
    temp = Path(tempfile.mkdtemp(prefix=".reprise-", dir=parent))
    try:
        yield temp
    finally:
        if temp.exists():
            shutil.rmtree(temp)


@contextmanager
def verrou(path, mode):
    fd = os.open(path, os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
    try:
        exige(stat.S_ISREG(os.fstat(fd).st_mode), f"verrou ordinaire requis : {path}")
        fcntl.flock(fd, mode)
        yield
    finally:
        os.close(fd)


def verifier_separation(*paths):
    resolved = [path.resolve() for path in paths]
    for i, current in enumerate(resolved):
        for other in resolved[:i]:
            exige(
                not current.is_relative_to(other) and not other.is_relative_to(current),
                "source, dépôt, répertoire du repère et cible doivent être distincts",
            )


def connexion_ro(path):
    fichier(path)
    return sqlite3.connect(path.resolve().as_uri() + "?mode=ro", uri=True, timeout=1)


def instantane(source, destination, suivi=None):
    echeance = time.monotonic() + SQLITE_LIMIT_SECONDS

    def progression(statut, restant, total):
        exige(time.monotonic() < echeance, "délai de sauvegarde SQLite dépassé")
        if suivi is not None:
            suivi(statut, restant, total)

    with closing(connexion_ro(source)) as entree, closing(sqlite3.connect(destination)) as sortie:
        entree.execute("PRAGMA trusted_schema = OFF")
        entree.backup(sortie, pages=8, progress=progression, sleep=0.05)
        mode, = sortie.execute("PRAGMA journal_mode = DELETE").fetchone()
        exige(mode == "delete", "la copie doit être autonome")


def calculer_metadonnees(database, prefixe):
    with closing(connexion_ro(database)) as db:
        db.execute("PRAGMA trusted_schema = OFF")
        exige(db.execute("PRAGMA application_id").fetchone() == (APPLICATION_ID,), "journal GFS2 requis")
        exige(db.execute("PRAGMA integrity_check").fetchall() == [("ok",)], "intégrité SQLite invalide")
        exige(db.execute("PRAGMA journal_mode").fetchone() == ("delete",), "copie SQLite non autonome")
        tetes = db.execute("SELECT id, input, n, head FROM shift").fetchall()
        exige(len(tetes) == 1, "tête SQLite invalide")
        identifiant, requete, nombre, tete = tetes[0]
        exige(
            identifiant == 1 and type(nombre) is int and 0 <= nombre <= MAX_ACTIONS,
            "tête SQLite invalide",
        )
        digest = hashlib.sha256()
        precedent = digest.hexdigest() if prefixe == 0 else None
        total = 0
        for seq, report in db.execute("SELECT seq, report FROM events ORDER BY seq"):
            exige(seq == total and total < nombre and isinstance(report, bytes), "suite d'événements invalide")
            digest.update(len(report).to_bytes(8, "big"))
            digest.update(report)
            total += 1
            if total == prefixe:
                precedent = digest.hexdigest()
        exige(total == nombre, "journal tronqué")
    return requete, nombre, tete, digest.hexdigest(), precedent


def lancer_moteur(binaire, copie, nombre):
    execution = subprocess.run(
        [binaire.resolve(strict=True), "replay-shift", copie / REQUEST, copie / JOURNAL, str(nombre)],
        capture_output=True,
        text=True,
        timeout=60,
    )
    exige(execution.returncode == 0, f"relecture GFS2 refusée : {execution.stderr.strip()}")
    return json.loads(execution.stdout)


def verifier_moteur(binaire, copie, nombre, requete, tete):
    resultat = lancer_moteur(binaire, copie, nombre)
    exige(
        resultat["input_sha256"] == requete and resultat["head_sha256"] == tete
        and resultat["restored_actions"] == resultat["committed_actions"] == nombre,
        "résultat du moteur incompatible avec le repère",
    )


def examiner(copie, binaire, ancien=None):
    prefixe = ancien["actions"] if ancien else None
    requete, nombre, tete, evenements, precedent = calculer_metadonnees(copie / JOURNAL, prefixe)
    exige(requete == empreinte(copie / REQUEST), "la requête ne correspond pas au journal")
    if ancien:
        exige(requete == ancien["requete_sha256"], "requête différente du repère")
        exige(nombre >= prefixe, "retour arrière avant le repère")
        exige(precedent == ancien["evenements_sha256"], "historique différent du repère")
        exige(nombre != prefixe or tete == ancien["tete_sha256"], "tête différente du repère")
    verifier_moteur(binaire, copie, nombre, requete, tete)
    return {
        "schema": SCHEMA,
        "actions": nombre,
        "requete_sha256": requete,
        "journal_sha256": empreinte(copie / JOURNAL),
        "tete_sha256": tete,
        "evenements_sha256": evenements,
    }


def verifier_repere(repere):
    exige(
        isinstance(repere, dict) and set(repere) == {"schema", "actions", *DIGEST_FIELDS}
        and repere["schema"] == SCHEMA
        and type(repere["actions"]) is int and 0 <= repere["actions"] <= MAX_ACTIONS
        and all(isinstance(repere[k], str) and re.fullmatch(r"[a-f0-9]{64}", repere[k]) for k in DIGEST_FIELDS),
        "format de repère externe invalide",
    )
    return repere


def lire_repere(path):
    with lecture(path) as stream:
        data = stream.read(4097)
    exige(len(data) <= 4096, "repère externe trop volumineux")
    return verifier_repere(json.loads(data))


def publier_repere(path, repere):
    with espace_temporaire(path.parent) as temp:
        nouveau = temp / "repere.json"
        nouveau.write_text(json.dumps(repere, sort_keys=True) + "\n", encoding="utf-8")
        synchroniser(nouveau)
        nouveau.replace(path)
        synchroniser(path.parent)


def verifier_fichiers(copie, repere):
    exige(empreinte(copie / REQUEST) == repere["requete_sha256"], "requête sauvegardée altérée")
    exige(empreinte(copie / JOURNAL) == repere["journal_sha256"], "journal sauvegardé altéré ou ancien")


def synchroniser_copie(copie):
    for nom in (REQUEST, JOURNAL):
        synchroniser(copie / nom)
    synchroniser(copie)


def enregistrer(requete, source, depot, repere, binaire, initialiser=False, suivi=None):
    verifier_separation(requete, source, depot, repere.parent)
    with verrou(repere.parent / f".{repere.name}.lock", fcntl.LOCK_EX):
        if initialiser:
            exige(not os.path.lexists(repere), "le repère existe déjà")
            ancien = None
        else:
            ancien = lire_repere(repere)
        with espace_temporaire(depot) as copie:
            copier(requete, copie / REQUEST, MAX_REQUEST_BYTES)
            instantane(source, copie / JOURNAL, suivi)
            nouveau = examiner(copie, binaire, ancien)
            cible = depot / nouveau["journal_sha256"]
            synchroniser_copie(copie)
            if os.path.lexists(cible):
                exige(stat.S_ISDIR(cible.lstat().st_mode), "emplacement de copie invalide")
                verifier_fichiers(cible, nouveau)
                synchroniser_copie(cible)
            else:
                copie.rename(cible)
            synchroniser(depot)
            publier_repere(repere, nouveau)
    return nouveau


def reprendre(depot, repere, cible, binaire):
    verifier_separation(depot, repere.parent, cible)
    with verrou(repere.parent / f".{repere.name}.lock", fcntl.LOCK_SH):
        attendu = lire_repere(repere)
        source = depot / attendu["journal_sha256"]
        exige(stat.S_ISDIR(source.lstat().st_mode), "emplacement de copie invalide")
        with verrou(cible.parent / f".{cible.name}.lock", fcntl.LOCK_EX):
            exige(not os.path.lexists(cible), "la cible existe déjà")
            with espace_temporaire(cible.parent) as copie:
                copier(source / REQUEST, copie / REQUEST, MAX_REQUEST_BYTES)
                copier(source / JOURNAL, copie / JOURNAL)
                verifier_fichiers(copie, attendu)
                exige(examiner(copie, binaire) == attendu, "la copie ne correspond pas au repère")
                synchroniser_copie(copie)
                copie.rename(cible)
                synchroniser(cible.parent)
    return attendu


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commandes = parser.add_subparsers(dest="commande", required=True)
    sauvegarder = commandes.add_parser("sauvegarder")
    sauvegarder.add_argument("requete", type=Path)
    sauvegarder.add_argument("journal", type=Path)
    sauvegarder.add_argument("--initialiser", action="store_true")
    reprendre_commande = commandes.add_parser("reprendre")
    reprendre_commande.add_argument("cible", type=Path)
    for commande in (sauvegarder, reprendre_commande):
        commande.add_argument("--depot", required=True, type=Path)
        commande.add_argument("--repere", required=True, type=Path)
        commande.add_argument("--binaire", required=True, type=Path)
    args = parser.parse_args()
    try:
        if args.commande == "sauvegarder":
            resultat = enregistrer(args.requete, args.journal, args.depot, args.repere, args.binaire, args.initialiser)
        else:
            resultat = reprendre(args.depot, args.repere, args.cible, args.binaire)
    except (Refus, OSError, sqlite3.Error, subprocess.TimeoutExpired, ValueError, KeyError) as error:
        print(f"Opération refusée : {error}", file=sys.stderr)
        return 1
    print(json.dumps(resultat, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
