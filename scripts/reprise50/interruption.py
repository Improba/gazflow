"""Tester une perte du processus d'export GFS2 dans un espace temporaire.
Usage dans le conteneur backend, depuis back/
python3 -B ../scripts/reprise50/interruption.py ../scripts ./target/debug/gazflow-back backup.json
L'entrée backup.json est produite par l'exemple surveillance42 backup.
"""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

if not __debug__:
    raise RuntimeError("Les assertions sont nécessaires")
scripts, binaire, entree = (Path(arg).resolve() for arg in sys.argv[1:4])
sys.path.insert(0, str(scripts / "reprise50"))
import bascule
from bascule import journal


def interrompre(etape, racine):
    # Seul le processus enfant est instrumenté. L'arrêt brutal fait sauter
    # les destructeurs Python, les blocs finally et la fermeture SQLite.
    def couper(point):
        if etape == point:
            os._exit(73)

    class Connexion(sqlite3.Connection):
        def executemany(self, sql, lignes):
            def serie():
                for i, ligne in enumerate(lignes):
                    if i == 19:
                        couper("19_sur_38")
                    yield ligne
            return super().executemany(sql, serie())

    ouvrir = sqlite3.connect
    def connexion(path, *args, **kwargs):
        if Path(path).name == "suite.sqlite":
            kwargs["factory"] = Connexion
        return ouvrir(path, *args, **kwargs)

    sync = journal.synchroniser
    def synchroniser(p):
        sync(p)
        if p == racine / "suite":
            couper("fragment_synchronise")
        if p.parent.parent == racine / "controle" and p.name == "repere.json":
            couper("avant_renommage")
        if p == racine / "controle":
            couper("marque_synchronisee")

    sqlite3.connect = connexion
    journal.synchroniser = synchroniser
    bascule.exporter(entree, racine / "primaire" / journal.JOURNAL,
                     racine / "suite", racine / "controle", binaire)


def jouer(base, *options):
    r = subprocess.run([binaire, "replay-shift", entree, base, *options],
                       capture_output=True, check=True, timeout=90)
    return json.loads(r.stdout)


def exercice(racine, etape):
    primaire, depot, suite, controle, cible = (
        racine / n for n in ("primaire", "depot", "suite", "controle", "cible")
    )
    for d in (primaire, depot, suite, controle):
        d.mkdir()
    base = primaire / journal.JOURNAL
    prefixe = jouer(base, "24")
    assert prefixe["pending_acknowledgements"] == 1
    assert bascule.sauvegarder(entree, base, depot, controle, binaire)["actions"] == 24
    temoin = jouer(base)
    assert len(temoin["receipts"]) == 30
    child = subprocess.run([sys.executable, "-B", __file__, scripts, binaire, entree,
                            etape, racine], timeout=120)
    assert child.returncode == 73, (etape, child.returncode)
    marque = (controle / bascule.FIN).exists()
    assert marque == (etape == "marque_synchronisee")
    assert len(list(suite.glob("*.sqlite"))) == int(etape != "19_sur_38")
    # Au moment de la première tentative de relève le chemin du primaire est absent.
    masque = racine / "hors_ligne"
    primaire.rename(masque)
    if not marque:
        try:
            bascule.basculer(entree, depot, suite, controle, cible, binaire)
        except FileNotFoundError as e:
            assert Path(e.filename) == controle / bascule.FIN, str(e)
        else:
            raise AssertionError("publication sans marque")
        assert not cible.exists()
        masque.rename(primaire)
        bascule.exporter(entree, base, suite, controle, binaire)
        primaire.rename(masque)
    resultat = bascule.basculer(entree, depot, suite, controle, cible, binaire)
    assert resultat["actions_du_repere"] == 24 and resultat["actions_transferees"] == 38
    relu = jouer(cible / journal.JOURNAL)
    for k in ("head_sha256", "input_sha256", "receipts", "pending_acknowledgements", "cycles"):
        assert temoin[k] == relu[k], k
    assert relu["restored_actions"] == 62
    return dict(coupure=etape, marque_visible=marque, nouvel_export=not marque,
                actions=relu["restored_actions"], recus=len(relu["receipts"]),
                tete=relu["head_sha256"], repertoires_temporaires_residuels=sum(
                    len(list(d.glob(".reprise-*"))) for d in (suite,controle)))


if len(sys.argv) > 4:
    interrompre(sys.argv[4], Path(sys.argv[5]))
    raise RuntimeError("coupure non déclenchée")
etapes = ["19_sur_38", "fragment_synchronise", "avant_renommage", "marque_synchronisee"]
resultats = []
for nom in etapes:
    with tempfile.TemporaryDirectory() as dossier:
        resultats.append(exercice(Path(dossier), nom))
print(json.dumps(resultats, indent=2))
