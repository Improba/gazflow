#!/usr/bin/env python3
"""Exercice indépendant de perte du primaire lors de la réplication GFS2."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import time

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "scripts/reprise54"))
import continuite
from continuite import journal

OUTIL = [sys.executable, "-B", continuite.__file__]


def ecrire(path, resultat):
    path.write_text(json.dumps(resultat, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def lire(path):
    return json.loads(path.read_bytes())


def lancer(cmd, *args, refus=None):
    debut = time.monotonic_ns()
    sortie = subprocess.run([*cmd, *args], capture_output=True, text=True, timeout=100)
    ms = round((time.monotonic_ns() - debut) / 1e6, 2)
    if refus is not None:
        assert sortie.returncode == 1 and not sortie.stdout and refus in sortie.stderr, sortie
        return sortie.stderr.strip(), ms
    sortie.check_returncode()
    return json.loads(sortie.stdout), ms


def options(distant, binaire):
    return ["--distant", distant, "--binaire", binaire]


def couper(point, binaire, distant, travail, actions):
    """Interrompre un véritable transfert sans sortir du processus proprement."""
    enfant = subprocess.run(
        [sys.executable, "-B", __file__, "panne", point, binaire, distant, travail, str(actions)],
        capture_output=True, text=True, timeout=100,
    )
    assert enfant.returncode == 73 and not enfant.stdout and not enfant.stderr, enfant


def panne(point, binaire, distant, travail, actions):
    if point == "copie_partielle":
        copier = journal.copier

        def partielle(source, cible, limite=None):
            if cible.name == journal.JOURNAL and cible.parent.parent == distant:
                with journal.lecture(source) as stream, cible.open("xb") as sortie:
                    sortie.write(stream.read(1024))
                journal.synchroniser(cible)
                os._exit(73)
            copier(source, cible, limite)

        journal.copier = partielle
    else:
        publier = journal.publier_repere

        def interrompre(path, etat):
            assert path == distant / continuite.ETAT
            if point == "marque_durable":
                publier(path, etat)
            os._exit(73)

        journal.publier_repere = interrompre
    continuite.avancer(distant, travail, binaire, "primaire", actions)
    raise AssertionError("l'interruption attendue n'a pas eu lieu")


def primaire(binaire, requete, distant, travail, audit):
    commun = options(distant, binaire) + ["--travail", travail]
    avance = [*OUTIL, "avancer", *commun, "--site", "primaire"]
    initial, t_initial = lancer(OUTIL, "initialiser", *commun, requete)
    assert initial["actions_durables"] == 0
    temps = []
    for frontiere in (8, 16, 23):
        prefixe, ms = lancer(avance, str(frontiere))
        assert prefixe["actions_durables"] == frontiere
        temps.append(ms)
    resultats = {}
    couper("marque_durable", binaire, distant, travail, 24)
    marque = (distant / continuite.ETAT).read_bytes()
    prefixe, t_reessai = lancer(avance, "24")
    assert (distant / continuite.ETAT).read_bytes() == marque
    assert prefixe["actions_durables"] == 24 and len(prefixe["recus_durables"]) == 12
    assert prefixe["acquittements_durables"] == 11 and prefixe["acquittements_en_attente"] == 1
    resultats["marque_durable_reponse_perdue"] = {
        "actions_apres_reessai": 24, "octets_marque_identiques": True, "temps_reessai_ms": t_reessai,
    }

    avant = set(distant.iterdir())
    couper("copie_partielle", binaire, distant, travail, 26)
    nouveau, = set(distant.iterdir()) - avant
    assert nouveau.name.startswith(".reprise-")
    assert (nouveau / journal.JOURNAL).stat().st_size == 1024
    assert (distant / continuite.ETAT).read_bytes() == marque
    resultats["copie_partielle"] = {"octets": 1024, "actions_durables": 24}

    avant = set(distant.iterdir())
    couper("avant_marque", binaire, distant, travail, 26)
    objet, = set(distant.iterdir()) - avant
    assert journal.empreinte(objet / journal.JOURNAL) == objet.name
    assert (distant / continuite.ETAT).read_bytes() == marque
    temoin = travail / "temoin"
    temoin.mkdir()
    continuite.copier_copie(objet, temoin)
    cmd = [binaire, "replay-shift", temoin / journal.REQUEST, temoin / journal.JOURNAL]
    tentative, _ = lancer(cmd, "26")
    assert tentative["restored_actions"] == 26 and tentative["pending_acknowledgements"] == 0
    assert tentative["receipts"] == prefixe["recus_durables"]
    resultats["objet_durable_avant_marque"] = {
        "actions_dans_objet": 26, "actions_durables": 24,
        "acquittements_dans_objet": 12, "acquittements_durables": 11,
    }
    final, _ = lancer(cmd)
    assert final["restored_actions"] == 26 and final["committed_actions"] == 62
    ecrire(audit / "primaire.json", {
        "prefixe": prefixe, "tentative": tentative, "temoin": final, "pannes": resultats,
        "temps_initialisation_ms": t_initial, "temps_lots_durables_ms": temps,
        "taille_copie_24_octets": sum(
            (distant / continuite.lire_etat(distant)["repere"]["journal_sha256"] / nom).stat().st_size
            for nom in (journal.REQUEST, journal.JOURNAL)
        ),
    })


def secours(binaire, distant, travail):
    commun = options(distant, binaire) + ["--travail", travail]
    refus_inactif, _ = lancer(
        OUTIL, "avancer", *commun, "--site", "secours", "25", refus="site producteur retiré ou inactif",
    )
    repere = continuite.lire_etat(distant)["repere"]
    refuse = travail / "distant-invalide"
    refuse.mkdir()
    invalide = options(refuse, binaire)
    cible = travail / "refusee"
    refus_marque, _ = lancer(OUTIL, "restaurer", *invalide, cible, refus=continuite.ETAT)
    shutil.copyfile(distant / continuite.ETAT, refuse / continuite.ETAT)
    refus_objet, _ = lancer(
        OUTIL, "restaurer", *invalide, cible, refus=repere["journal_sha256"],
    )
    shutil.copytree(distant / repere["journal_sha256"], refuse / repere["journal_sha256"])
    with (refuse / repere["journal_sha256"] / journal.JOURNAL).open("ab") as flux:
        flux.write(b"\0")
    (travail / "scratch").mkdir()
    refus_altere, _ = lancer(
        OUTIL, "promouvoir", *invalide, "--travail", travail / "scratch", refus="journal sauvegardé altéré",
    )
    assert continuite.lire_etat(refuse)["site"] == "primaire" and not cible.exists()
    refus_altere_restauration, _ = lancer(
        OUTIL, "restaurer", *invalide, cible, refus="journal sauvegardé altéré",
    )
    assert not cible.exists()
    restaure, t_promotion = lancer(OUTIL, "promouvoir", *commun)
    repetee, _ = lancer(OUTIL, "promouvoir", *commun)
    assert restaure == repetee and restaure["site_actif"] == "secours"
    assert restaure["actions_durables"] == 24 and restaure["acquittements_durables"] == 11
    cible24 = travail / "releve24"
    relu, t_releve = lancer(OUTIL, "restaurer", *options(distant, binaire), cible24)
    assert relu == restaure
    reprises = []
    for numero in range(5):
        autre = travail / f"releve-mesure-{numero}"
        replique, duree = lancer(OUTIL, "restaurer", *options(distant, binaire), autre)
        assert replique == relu
        reprises.append(duree)
        shutil.rmtree(autre)
    refus_cible, _ = lancer(
        OUTIL, "restaurer", *options(distant, binaire), cible24, refus="la cible existe déjà",
    )
    avance = [*OUTIL, "avancer", *commun, "--site", "secours"]
    refus_retour, _ = lancer(avance, "23", refus="nombre d'actions antérieur")
    avant = set(distant.iterdir())
    with ThreadPoolExecutor(max_workers=2) as groupe:
        envois = [groupe.submit(lancer, avance, "25") for _ in range(2)]
        (repetition, dt1), (reponse_repetition, dt2) = [envoi.result() for envoi in envois]
    assert repetition == reponse_repetition and repetition["actions_durables"] == 25
    assert len(set(distant.iterdir()) - avant) == 1
    assert repetition["recus_durables"] == relu["recus_durables"]
    assert repetition["acquittements_durables"] == 11 and repetition["acquittements_en_attente"] == 1
    confirme, t_confirmation = lancer(avance, "26")
    assert confirme["recus_durables"] == relu["recus_durables"]
    assert confirme["acquittements_durables"] == 12 and confirme["acquittements_en_attente"] == 0
    complet, t_suite = lancer(avance, "62")
    assert complet["actions_durables"] == 62 and complet["serie_complete"]
    assert len(complet["recus_durables"]) == complet["acquittements_durables"] == 30
    finale, _ = lancer(OUTIL, "restaurer", *options(distant, binaire), travail / "releve62")
    assert finale == complet
    objets = [p for p in distant.iterdir() if p.is_dir() and not p.name.startswith(".")]
    ecrire(travail / "secours.json", {
        "prefixe": restaure, "confirme": confirme, "final": finale,
        "temps_promotion_ms": t_promotion, "temps_premiere_releve_ms": t_releve,
        "temps_releves_ms": reprises, "temps_median_releve_ms": statistics.median(reprises),
        "temps_nouvelle_reception_et_reessai_concurrents_ms": [dt1, dt2],
        "objets_publies_pour_deux_appels_concurrents": 1,
        "temps_confirmation_ms": t_confirmation,
        "temps_avance_26_62_ms": t_suite,
        "copies_distantes": len(objets),
        "taille_copies_distantes_octets": sum(
            (p / nom).stat().st_size for p in objets for nom in (journal.REQUEST, journal.JOURNAL)
        ),
        "refus": {
            "secours_avant_promotion": refus_inactif,
            "repere_absent": refus_marque, "copie_absente": refus_objet,
            "promotion_copie_alteree": refus_altere, "restauration_copie_alteree": refus_altere_restauration,
            "cible_existante": refus_cible, "coupure_anterieure": refus_retour,
        },
    })


def retour(binaire, distant, travail):
    refus, _ = lancer(
        OUTIL, "avancer", *options(distant, binaire), "--travail", travail,
        "--site", "primaire", "62", refus="site producteur retiré ou inactif",
    )
    print(refus)


def redemarrer(binaire, travail):
    copie = travail / "releve62"
    observe, duree = lancer([binaire, "replay-shift"], copie / journal.REQUEST, copie / journal.JOURNAL)
    assert observe["restored_actions"] == observe["committed_actions"] == 62
    assert observe["pending_acknowledgements"] == 0
    ecrire(travail / "redemarrage.json", {"temps_ms": duree, "resultat": observe})


def comparer(travail, audit):
    primaire = lire(audit / "primaire.json")
    releve = lire(travail / "secours.json")
    redemarrage = lire(travail / "redemarrage.json")
    prefixe = releve.pop("prefixe")
    assert prefixe == dict(primaire.pop("prefixe"), site_actif="secours")
    confirme = releve.pop("confirme")
    tentative = primaire.pop("tentative")
    assert confirme["tete_sha256"] == tentative["head_sha256"]
    assert confirme["recus_durables"] == tentative["receipts"]
    final = releve.pop("final")
    assert final["tete_sha256"] == redemarrage["resultat"]["head_sha256"]
    recus = final["recus_durables"]
    assert recus == redemarrage["resultat"]["receipts"]
    attendu = primaire.pop("temoin")["receipts"]
    assert recus[:12] == attendu[:12]

    def sans_empreinte(recu):
        return {k: v for k, v in recu.items() if k != "record_sha256"}

    assert list(map(sans_empreinte, recus)) == list(map(sans_empreinte, attendu))
    emissions = [recu["issued_utc_ms"] for recu in recus]
    assert emissions == sorted(set(emissions)) and len(emissions) == 30
    releve["refus"]["retour_primaire"] = (audit / "retour.txt").read_text().strip()
    releve["refus"]["volume_lecture_seule"] = (audit / "lecture-seule.txt").read_text().strip()
    print(json.dumps({
        "primaire": primaire, "secours": releve, "temps_redemarrage_ms": redemarrage["temps_ms"],
        "actions_confirmees_avant_perte": 24, "actions_confirmees_perdues": 0,
        "actions_sans_confirmation_reprises": 2, "actions_finales": 62,
        "premiers_recus_identiques": 12, "recus_uniques_ordonnes": 30,
        "recus_identiques_apres_redemarrage": 30, "acquittements_finaux": 30,
        "premiere_reception_conservee_utc_ms": recus[11]["received_utc_ms"],
    }, indent=2, sort_keys=True))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sous_commandes = parser.add_subparsers(dest="commande", required=True)
    for action, champs in (
        (primaire, "binaire requete distant travail audit"),
        (secours, "binaire distant travail"),
        (retour, "binaire distant travail"),
        (redemarrer, "binaire travail"),
        (comparer, "travail audit"),
        (panne, "point binaire distant travail actions"),
    ):
        commande = sous_commandes.add_parser(action.__name__)
        commande.set_defaults(action=action)
        for champ in champs.split():
            type_champ = str if champ == "point" else int if champ == "actions" else Path
            commande.add_argument(champ, type=type_champ)
    arguments = vars(parser.parse_args())
    action = arguments.pop("action")
    del arguments["commande"]
    action(**arguments)


if __name__ == "__main__":
    main()
