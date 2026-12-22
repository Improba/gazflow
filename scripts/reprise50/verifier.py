#!/usr/bin/env python3
"""Vérifie chaque étape du basculement GFS2 pour surveillance42 backup."""

import argparse
from contextlib import closing
import json
from pathlib import Path
import shutil
import sqlite3
import statistics
import subprocess
import sys
import time

import bascule
from bascule import journal

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "docs/testing/surveillance42"))
from audit import score


def lancer(cmd, *args, refus=None):
    depart = time.perf_counter_ns()
    sortie = subprocess.run([*cmd, *args], capture_output=True, text=True, timeout=90)
    duree = (time.perf_counter_ns() - depart) / 1e6
    if refus is not None:
        assert sortie.returncode == 1 and refus in sortie.stderr, sortie.stderr
        return sortie.stderr.strip(), duree
    sortie.check_returncode()
    return json.loads(sortie.stdout), duree


def ecrire(path, resultat):
    path.write_text(json.dumps(resultat, indent=2, sort_keys=True) + "\n", encoding="utf-8")


OUTIL = [sys.executable, "-B", Path(bascule.__file__)]


def primaire(binaire, requete, source, depot, suite, controle, audit):
    options = ["--binaire", binaire, "--controle", controle]
    local = source / journal.REQUEST
    base = source / journal.JOURNAL
    journal.copier(requete, local, journal.MAX_REQUEST_BYTES)
    assert bascule.nombre_actions(local) == 62
    prefixe, _ = lancer([binaire, "replay-shift"], local, base, "24")
    repere, copie_ms = lancer(OUTIL, "sauvegarder", local, base, "--depot", depot, *options)
    assert repere["actions"] == 24 and prefixe["head_sha256"] == repere["tete_sha256"]
    assert prefixe["pending_acknowledgements"] == 1
    lancer(OUTIL, "exporter", local, base, "--suite", suite, *options, refus="série source incomplète")
    assert not (controle / bascule.FIN).exists() and not list(suite.iterdir())
    final, _ = lancer([binaire, "replay-shift"], local, base)
    fin, transfert_ms = lancer(OUTIL, "exporter", local, base, "--suite", suite, *options)
    assert fin["actions"] == 62 and fin["tete_sha256"] == final["head_sha256"]
    ecrire(audit / "backup-prefix.json", prefixe)
    ecrire(audit / "backup-out.json", final)
    ecrire(audit / "primaire.json", {
        "actions_du_repere": repere["actions"],
        "actions_a_la_perte": fin["actions"],
        "copie_octets": (depot / (repere["journal_sha256"] + ".sqlite")).stat().st_size,
        "suffixe_octets": (suite / (fin["suite_sha256"] + ".sqlite")).stat().st_size,
        "temps_copie_ms": round(copie_ms, 1),
        "temps_export_ms": round(transfert_ms, 1),
        "export_avant_fin_refuse": True,
    })


def controler_refus(binaire, requete, depot, suite, controle, cible):
    conditions = json.loads((controle / bascule.FIN).read_bytes())
    vrai_fragment = suite / (conditions["suite_sha256"] + ".sqlite")
    essais = cible / "refus"
    essais.mkdir()
    resultats = {}

    def essai(nom, motif, variation=None, entree=requete):
        destination = essais / nom
        controles = destination / "controle"
        transfert = destination / "transfert"
        transfert.mkdir(parents=True)
        shutil.copytree(controle, controles)
        fragment = transfert / vrai_fragment.name
        shutil.copyfile(vrai_fragment, fragment)
        marque = dict(conditions)
        if variation is not None:
            variation(fragment, marque)
        fin_path = controles / bascule.FIN
        if marque:
            ecrire(fin_path, marque)
        else:
            fin_path.unlink()
        sortie = destination / "cible"
        refus, _ = lancer(OUTIL, "basculer", entree, sortie, "--depot", depot,
                          "--suite", transfert, "--controle", controles, "--binaire", binaire,
                          refus=motif)
        assert not sortie.exists()
        resultats[nom] = refus

    def changer_fragment(modifier):
        def modifier_et_annoncer(fragment, marque):
            with closing(sqlite3.connect(fragment)) as db, db:
                modifier(db)
            marque["suite_sha256"] = journal.empreinte(fragment)
            fragment.rename(fragment.parent / (marque["suite_sha256"] + ".sqlite"))
        return modifier_et_annoncer

    def permuter(db):
        rows = db.execute("SELECT seq, report FROM events WHERE length(report)>0 ORDER BY seq LIMIT 2").fetchall()
        (a, premier), (b, second) = rows
        db.executemany("UPDATE events SET report=? WHERE seq=?", [(second, a), (premier, b)])

    mauvaise_requete = essais / "requete-modifiee.json"
    mauvaise_requete.write_bytes(requete.read_bytes() + b"\n")
    essai("entrees_differentes", "requête sauvegardée altérée", entree=mauvaise_requete)
    essai("marque_absente", bascule.FIN, lambda _, marque: marque.clear())
    essai("fin_ancienne", "série annoncée incomplète", lambda _, marque: marque.update(actions=61))
    essai("fragment_absent", ".sqlite", lambda fragment, _: fragment.unlink())
    essai("fragment_altere", "fragment altéré",
          lambda fragment, _: fragment.write_bytes(fragment.read_bytes() + b"\0"))
    essai("trou", "suite non contiguë",
          changer_fragment(lambda db: db.execute("DELETE FROM events WHERE seq=31")))
    essai("queue_manquante", "suite tronquée",
          changer_fragment(lambda db: db.execute("DELETE FROM events WHERE seq=61")))
    essai("permutation", "relecture GFS2 refusée", changer_fragment(permuter))
    essai("tete_incoherente", "relecture GFS2 refusée",
          lambda _, marque: marque.update(tete_sha256="0" * 64))
    return resultats


def secours(binaire, requete, depot, suite, controle, cible):
    options = ["--binaire", binaire, "--controle", controle]
    journal_final = cible / "releve"
    args = ["basculer", requete, "--depot", depot, "--suite", suite, *options]
    reprise, premier_ms = lancer(OUTIL, *args, journal_final)
    assert reprise["actions_du_repere"] == 24 and reprise["actions_transferees"] == 38
    lancer(OUTIL, *args, journal_final, refus="la cible existe déjà")
    durees = []
    for i in range(5):
        autre = cible / f"mesure-{i}"
        repetee, duree = lancer(OUTIL, *args, autre)
        assert repetee == reprise
        durees.append(round(duree, 1))
        shutil.rmtree(autre)
    ecrire(cible / "essai.json", {
        **reprise, "temps_premier_basculement_ms": round(premier_ms, 1),
        "temps_basculement_ms": durees, "temps_median_basculement_ms": statistics.median(durees),
        "refus": controler_refus(binaire, requete, depot, suite, controle, cible),
        "reprise_vers_une_cible_existante_refusee": True,
    })


def redemarrer(binaire, cible):
    base = cible / "releve"
    resultat, duree = lancer([binaire, "replay-shift"], base / journal.REQUEST, base / journal.JOURNAL)
    assert resultat["restored_actions"] == resultat["committed_actions"] == 62
    assert resultat["schedule_complete"] and resultat["pending_acknowledgements"] == 0
    ecrire(cible / "redemarrage.json", {"temps_ms": round(duree, 1), "resultat": resultat})


def comparer(requete, audit, cible):
    final = json.loads((audit / "backup-out.json").read_bytes())
    redemarrage = json.loads((cible / "redemarrage.json").read_bytes())
    reprise = json.loads((cible / "essai.json").read_bytes())
    assert redemarrage["resultat"] == dict(final, restored_actions=62)
    assert reprise["tete_sha256"] == final["head_sha256"]
    shutil.copyfile(requete, audit / "backup.json")
    ecrire(audit / "backup-replay.json", redemarrage["resultat"])
    alarmes = score(audit, "backup")
    assert alarmes["reception_s"] == [67, 67, 67, None]
    assert not alarmes["false_minutes"] and not alarmes["ambiguous"]
    return {
        "source": json.loads((audit / "primaire.json").read_bytes()),
        "basculement": reprise, "redemarrage_ms": redemarrage["temps_ms"],
        "actions_perdues_sur_la_serie_transferee": 0, "recus_identiques_en_ordre": final["cycles"],
        "acquittements_en_attente": final["pending_acknowledgements"], "alarmes": alarmes,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    sous_commandes = parser.add_subparsers(dest="commande", required=True)
    for commande, champs in (
        ("primaire", "binaire requete source depot suite controle audit"),
        ("secours", "binaire requete depot suite controle cible"),
        ("redemarrer", "binaire cible"),
        ("comparer", "requete audit cible"),
    ):
        sous_commande = sous_commandes.add_parser(commande)
        for champ in champs.split():
            sous_commande.add_argument(champ, type=Path)
    arguments = vars(parser.parse_args())
    commande = arguments.pop("commande")
    resultat = {"primaire": primaire, "secours": secours,
                "redemarrer": redemarrer, "comparer": comparer}[commande](**arguments)
    if resultat:
        print(json.dumps(resultat, indent=2, sort_keys=True))
