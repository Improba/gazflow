#!/usr/bin/env python3
"""Banc de reprise avec la vraie commande replay-shift et une requête surveillance42."""

from contextlib import closing
import json
from pathlib import Path
import shutil
import sqlite3
import statistics
import subprocess
import sys
import time
from unittest.mock import patch

import journal


def replay(binaire, dossier, actions=None):
    commande = [binaire, "replay-shift", dossier / journal.REQUEST, dossier / journal.JOURNAL]
    if actions is not None:
        commande.append(str(actions))
    sortie = subprocess.run(commande, capture_output=True, text=True, timeout=60, check=True)
    return json.loads(sortie.stdout)


def chronometrer(action):
    debut = time.perf_counter_ns()
    resultat = action()
    return resultat, (time.perf_counter_ns() - debut) / 1e6


def mediane(valeurs):
    return round(statistics.median(valeurs), 1)


def refus(action, motif):
    try:
        action()
    except (journal.Refus, OSError) as exc:
        assert motif in str(exc), exc
    else:
        raise AssertionError(f"acceptation inattendue ({motif})")


def sans_empreinte(recus):
    return [{cle: val for cle, val in recu.items() if cle != "record_sha256"} for recu in recus]


def apres_indisponibilite(binaire, fixture, racine):
    source, depot, controle, cible = (racine / nom for nom in ("source", "depot", "controle", "cible"))
    for dossier in (source, depot, controle):
        dossier.mkdir(parents=True)
    repere = controle / "repere.json"
    requete, database = source / journal.REQUEST, source / journal.JOURNAL
    programme = json.loads(fixture.read_bytes())
    delai_ms = 2 * 60 * 60 * 1000
    for action in programme["actions"][24:]:
        action["utc_ms"] += delai_ms
    requete.write_text(json.dumps(programme), encoding="utf-8")
    outil = [
        sys.executable, "-B", str(Path(journal.__file__).resolve()),
    ]
    options = ["--depot", depot, "--repere", repere, "--binaire", binaire]

    def cli(commande, *args):
        retour = subprocess.run(
            [*outil, commande, *args, *options], capture_output=True, text=True, timeout=60, check=True,
        )
        return json.loads(retour.stdout)

    replay(binaire, source, 22)
    ancien = cli("sauvegarder", requete, database, "--initialiser")
    assert ancien["actions"] == 22
    prefixe = replay(binaire, source, 24)
    with patch.object(journal, "publier_repere", side_effect=OSError("interruption avant le repère")):
        refus(
            lambda: journal.enregistrer(requete, database, depot, repere, binaire),
            "interruption avant le repère",
        )
    assert journal.lire_repere(repere) == ancien and len(list(depot.iterdir())) == 2
    avant_publication = racine / "avant-publication"
    assert cli("reprendre", avant_publication) == ancien
    assert replay(binaire, avant_publication, 22)["restored_actions"] == 22

    dernier = cli("sauvegarder", requete, database)
    assert dernier["actions"] == 24
    shutil.rmtree(source)
    retour, secours_ms = chronometrer(lambda: cli("reprendre", cible))
    assert retour == dernier
    termine, reste_ms = chronometrer(lambda: replay(binaire, cible))
    assert termine["receipts"][:12] == prefixe["receipts"]
    assert termine["restored_actions"] == 24 and termine["pending_acknowledgements"] == 0
    retardataires = termine["receipts"][12:]
    assert all(not recu["withdrawals_kg_s"] for recu in retardataires)
    return {
        "pause_synthetique_ajoutee_ms": delai_ms,
        "recus_au_total": len(termine["receipts"]),
        "recus_du_suffixe_sans_proposition": len(retardataires),
        "temps_un_passage_ms": {
            "restauration_et_validation_via_cli": round(secours_ms, 1),
            "rejeu_du_suffixe": round(reste_ms, 1),
        },
    }


def executer(binaire, fixture, racine):
    racine.mkdir()
    source, depot, controle, cible = (racine / nom for nom in ("source", "depot", "controle", "cible"))
    for dossier in (source, depot, controle):
        dossier.mkdir()
    repere = controle / "repere.json"
    requete, database = source / journal.REQUEST, source / journal.JOURNAL
    shutil.copyfile(fixture, requete)
    assert len(json.loads(requete.read_bytes())["actions"]) == 62

    def sauvegarder(initialiser=False, suivi=None, dossier=source):
        return journal.enregistrer(
            dossier / journal.REQUEST, dossier / journal.JOURNAL, depot, repere, binaire,
            initialiser, suivi,
        )

    def reprendre(destination=cible):
        return journal.reprendre(depot, repere, destination, binaire)

    prefixe22 = replay(binaire, source, 22)
    assert prefixe22["cycles"] == len(prefixe22["receipts"]) == 11
    refus(sauvegarder, "repere.json")
    assert not list(depot.iterdir())

    with closing(sqlite3.connect(database)) as session_wal:
        assert session_wal.execute("PRAGMA journal_mode = WAL").fetchone() == ("wal",)
        session_wal.execute("BEGIN IMMEDIATE")
        session_wal.execute("UPDATE shift SET n=23")
        # La session WAL est ouverte et possède une transaction non validée.
        ancien, sauvegarde_initiale_ms = chronometrer(lambda: sauvegarder(initialiser=True))
        assert ancien["actions"] == 22
        assert ancien["tete_sha256"] == prefixe22["head_sha256"]
        session_wal.rollback()

        phases = []
        prefixe24 = None

        def pendant_copie(statut, restant, total):
            nonlocal prefixe24
            if statut == sqlite3.SQLITE_OK and restant > 0 and not phases:
                phases.append((restant, total))
                # Le processus SQLite/Rust valide les actions 23 et 24
                # après le premier transfert de pages et avant la fin de la copie.
                prefixe24 = replay(binaire, source, 24)
                assert (source / "journal.sqlite-wal").stat().st_size > 32

        dernier, sauvegarde_concurrente_ms = chronometrer(lambda: sauvegarder(suivi=pendant_copie))
        assert phases and prefixe24 is not None
        assert dernier["actions"] == 24
        assert dernier["tete_sha256"] == prefixe24["head_sha256"]
        assert prefixe24["cycles"] == len(prefixe24["receipts"]) == 12
        assert prefixe24["pending_acknowledgements"] == 1
        assert prefixe24["receipts"][:11] == prefixe22["receipts"]
        assert prefixe24["receipts"][11]["received_utc_ms"] == 87_067_000

    courant = depot / dernier["journal_sha256"]
    version_ancienne = depot / ancien["journal_sha256"]
    bytes_repere = repere.read_bytes()
    refus(lambda: sauvegarder(initialiser=True), "existe déjà")
    refus(lambda: sauvegarder(dossier=version_ancienne), "distincts")
    clone_ancien = racine / "ancienne-source"
    shutil.copytree(version_ancienne, clone_ancien)
    refus(lambda: sauvegarder(dossier=clone_ancien), "retour arrière")

    branche = racine / "branche"
    branche.mkdir()
    shutil.copyfile(requete, branche / journal.REQUEST)
    autre = replay(binaire, branche, 28)
    assert autre["committed_actions"] > dernier["actions"]
    refus(lambda: sauvegarder(dossier=branche), "historique différent du repère")

    intact = racine / "copie-intacte"
    courant.rename(intact)
    refus(reprendre, dernier["journal_sha256"])
    assert not cible.exists()
    shutil.copytree(version_ancienne, courant)
    refus(reprendre, "journal sauvegardé altéré ou ancien")
    assert not cible.exists()
    shutil.rmtree(courant)
    shutil.copytree(intact, courant)
    with (courant / journal.REQUEST).open("ab") as sortie:
        sortie.write(b"\n")
    refus(reprendre, "requête sauvegardée altérée")
    assert not cible.exists()
    shutil.copytree(intact, courant, dirs_exist_ok=True)
    with closing(sqlite3.connect(courant / journal.JOURNAL)) as db:
        db.execute("UPDATE events SET report=x'00' WHERE seq=23")
        db.commit()
    refus(reprendre, "journal sauvegardé altéré")
    assert not cible.exists()
    shutil.rmtree(courant)
    intact.rename(courant)

    mauvais = racine / "source-alteree"
    shutil.copytree(courant, mauvais)
    replay(binaire, mauvais, 25)
    with closing(sqlite3.connect(mauvais / journal.JOURNAL)) as db:
        db.execute("UPDATE events SET report=x'00' WHERE seq=24")
        db.commit()
    refus(lambda: sauvegarder(dossier=mauvais), "relecture GFS2 refusée")
    assert repere.read_bytes() == bytes_repere

    # Les validations suivantes n'ont été écrites que sur le support source.
    avant_perte = replay(binaire, source)
    assert avant_perte["restored_actions"] == 24
    assert avant_perte["receipts"][:12] == prefixe24["receipts"]
    assert len(avant_perte["receipts"]) == 30
    assert avant_perte["pending_acknowledgements"] == 0
    shutil.rmtree(source)
    shutil.rmtree(clone_ancien)
    shutil.rmtree(branche)
    shutil.rmtree(mauvais)

    retour, secours_ms = chronometrer(reprendre)
    assert retour == dernier and repere.read_bytes() == bytes_repere
    restauration, lecture_ms = chronometrer(lambda: replay(binaire, cible, 24))
    assert restauration == {**prefixe24, "restored_actions": 24}
    assert sorted(p.name for p in cible.iterdir()) == [journal.JOURNAL, journal.REQUEST]
    refus(reprendre, "la cible existe déjà")
    assert avant_perte["head_sha256"] != restauration["head_sha256"]
    actions_perdues = avant_perte["committed_actions"] - restauration["committed_actions"]
    recus_perdus = len(avant_perte["receipts"]) - len(restauration["receipts"])
    acquittements_perdus = (
        avant_perte["cycles"] - avant_perte["pending_acknowledgements"]
        - (restauration["cycles"] - restauration["pending_acknowledgements"])
    )
    assert (actions_perdues, recus_perdus, acquittements_perdus) == (38, 18, 19)

    termine, suffixe_ms = chronometrer(lambda: replay(binaire, cible))
    assert termine["schedule_complete"] and termine["pending_acknowledgements"] == 0
    assert termine["restored_actions"] == 24
    assert termine["receipts"][:12] == prefixe24["receipts"]
    assert sans_empreinte(termine["receipts"]) == sans_empreinte(avant_perte["receipts"])
    emissions = [r["issued_utc_ms"] for r in termine["receipts"]]
    assert emissions == sorted(set(emissions)) and len(emissions) == 30
    assert replay(binaire, cible) == {**termine, "restored_actions": 62}

    restaurations_ms, lectures_ms, suffixes_ms = [], [], []
    for i in range(5):
        echantillon = racine / f"mesure-{i}"
        _, duree = chronometrer(lambda: reprendre(echantillon))
        restaurations_ms.append(duree)
        _, duree = chronometrer(lambda: replay(binaire, echantillon, 24))
        lectures_ms.append(duree)
        _, duree = chronometrer(lambda: replay(binaire, echantillon))
        suffixes_ms.append(duree)
        shutil.rmtree(echantillon)

    return {
        "indisponibilite_synthetique": apres_indisponibilite(binaire, fixture, racine / "pause"),
        "actions_du_repere_initial": ancien["actions"],
        "actions_du_dernier_repere": dernier["actions"],
        "actions_avant_perte_du_support": avant_perte["committed_actions"],
        "contenu_du_dernier_repere_octets": (courant / journal.JOURNAL).stat().st_size
        + (courant / journal.REQUEST).stat().st_size,
        "premiere_reception_du_cycle_11_utc_ms": restauration["receipts"][11]["received_utc_ms"],
        "recus_presents_a_la_reprise": len(restauration["receipts"]),
        "acquittements_en_attente_a_la_reprise": restauration["pending_acknowledgements"],
        "perte_avant_rejeu": {
            "actions": actions_perdues,
            "recus": recus_perdus,
            "acquittements": acquittements_perdus,
        },
        "recus_apres_rejeu": len(termine["receipts"]),
        "premier_transfert_sqlite": {"pages_restantes": phases[0][0], "pages_totales": phases[0][1]},
        "temps_un_passage_ms": {
            "sauvegarde_transaction_ouverte": round(sauvegarde_initiale_ms, 1),
            "sauvegarde_avec_deux_actions_concurrentes": round(sauvegarde_concurrente_ms, 1),
            "restauration_et_validation": round(secours_ms, 1),
            "lecture_du_prefixe": round(lecture_ms, 1),
            "rejeu_du_suffixe": round(suffixe_ms, 1),
        },
        "temps_medians_ms_5_passages": {
            "restauration_et_validation": mediane(restaurations_ms),
            "lecture_du_prefixe": mediane(lectures_ms),
            "rejeu_du_suffixe": mediane(suffixes_ms),
        },
    }


if __name__ == "__main__":
    print(json.dumps(executer(*(Path(p).resolve() for p in sys.argv[1:])), indent=2, sort_keys=True))
