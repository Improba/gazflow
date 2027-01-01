#!/usr/bin/env python3
"""Pilote l'application installée comme le ferait un utilisateur.

Utilise WebKitWebDriver sous Linux et msedgedriver sous Windows, sans
dépendance Python. Les résultats attendus sont ceux de la version web.
"""
import argparse
import base64
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

WINDOWS = os.name == "nt"
PORT = 4499


def http(url, payload=None, method=None, timeout=200):
    data = None if payload is None else json.dumps(payload).encode()
    request = urllib.request.Request(url, data, {"Content-Type": "application/json"}, method=method)
    with urllib.request.urlopen(request, timeout=timeout) as response:
        return response.status, response.read()


class Window:
    def __init__(self, app):
        if WINDOWS:
            # Sans ce dossier, celui de l'application, le pilote crée un profil jetable à chaque ouverture.
            profile = str(Path(os.environ["LOCALAPPDATA"]) / "fr.improba.gazflow")
            options = {"browserName": "webview2", "ms:edgeOptions": {
                "binary": app, "args": [], "webviewOptions": {"userDataFolder": profile}}}
        else:
            options = {"webkitgtk:browserOptions": {"binary": app, "args": []}}
        self.base = f"http://127.0.0.1:{PORT}/session"
        self.base += "/" + self.call("", {"capabilities": {"alwaysMatch": options}})["sessionId"]

    def call(self, path, payload=None, method=None):
        try:
            return json.loads(http(self.base + path, payload, method)[1])["value"]
        except urllib.error.HTTPError as error:
            raise RuntimeError(error.read().decode()) from error

    def js(self, body, *args):
        return self.call("/execute/sync", {"script": body, "args": list(args)})

    def ask(self, expression):
        """Évalue une promesse dans la page."""
        return self.call("/execute/async", {"args": [], "script":
                         f"const done = arguments[0]; ({expression}).then(done, e => done('ERREUR ' + e));"})

    def until(self, what, body, *args, seconds=60):
        limit = time.monotonic() + seconds
        last = None
        while time.monotonic() < limit:
            try:
                last = self.js(body, *args)
                if last:
                    return last
            except RuntimeError as error:  # page en cours de remplacement
                last = error
            time.sleep(0.3)
        raise AssertionError(f"attente dépassée : {what} ({last})\n{self.text()[-1500:]}")

    def click(self, label, tag="button, a, [role=switch], [role=tab]"):
        self.until(f"bouton {label}", """
          const found = [...document.querySelectorAll(arguments[1])].find(e =>
            (e.innerText.trim().endsWith(arguments[0]) || (e.getAttribute('aria-label') || '').startsWith(arguments[0]))
            && !e.disabled && e.getAttribute('aria-disabled') !== 'true');
          if (found) found.click();
          return !!found;""", label, tag)

    def text(self):
        return self.js("return document.body.innerText")

    def see(self, text, seconds=60):
        self.until(text, "return document.body.innerText.includes(arguments[0])", text, seconds=seconds)

    def shot(self, path):
        path.write_bytes(base64.b64decode(self.call("/screenshot")))

    def close(self):
        self.call("", method="DELETE")


def opened(window):
    window.see("Étude de réseau", seconds=120)
    window.see("Vérifier la nomination")
    origin = window.js("return location.origin")
    assert re.fullmatch(r"http://127\.0\.0\.1:\d+", origin), origin
    return origin


def refused(origin):
    """Un autre programme du poste ne lit rien."""
    for path in ("/", "/api/v2/networks", "/window/" + "0" * 64):
        try:
            http(origin + path)
        except urllib.error.HTTPError as error:
            assert error.code == 403, error.code
        else:
            raise AssertionError(f"{path} lisible sans la fenêtre")


def stopped(origin):
    for _ in range(40):
        try:
            http(origin + "/", timeout=2)
        except urllib.error.HTTPError:
            time.sleep(0.25)
        except OSError:
            return
    raise AssertionError("le moteur tourne encore après la fermeture")


def nomination(window, example, limiting, margin):
    window.click(example)
    time.sleep(0.5)
    window.click("Vérifier la nomination")
    window.see("Nomination vérifiée", seconds=180)
    row = window.until("tableau", """
      const row = document.querySelector('[aria-label="Pressions et débits par point"] tbody tr');
      return row && row.innerText.includes(arguments[0]) && row.innerText.replace(/\\u202f|\\u00a0/g, ' ');""", limiting)
    assert margin in row, (margin, row)
    print(f"{example} : point limitant {limiting}, {margin} bar, identique à la version web")


def shapefiles(window, corpus):
    """Importe deux shapefiles en Lambert 93, donc avec la base de projections installée."""
    files = {name: base64.b64encode((corpus / name).read_bytes()).decode() for name in ("noeuds.zip", "conduites.zip")}
    mapping = json.dumps((corpus / "mapping.json").read_text("utf-8"))
    received = window.ask("""(async () => {
      const file = text => new Blob([Uint8Array.from(atob(text), c => c.charCodeAt(0))]);
      const form = new FormData();
      form.append('format', 'cartography');
      form.append('mapping', %s);
      form.append('nodes', file('%s'), 'noeuds.zip');
      form.append('edges', file('%s'), 'conduites.zip');
      return await (await fetch('/api/v2/networks/import', { method: 'POST', body: form })).json();
    })()""" % (mapping, files["noeuds.zip"], files["conduites.zip"]))
    try:
        network = received["document"]["network"]
    except (KeyError, TypeError):
        raise AssertionError(f"import cartographique refusé : {received}") from None
    length = network["edges"][0]["length_m"]
    assert [node["id"] for node in network["nodes"]] == ["001", "Orée"], network["nodes"]
    assert abs(length - 11663.0419) < 0.001, length
    print(f"Shapefiles importés et reprojetés, conduite de {length:.3f} m")


def save_csv(window, target):
    target.unlink(missing_ok=True)
    window.click("Tous les points en CSV")
    time.sleep(3)
    if WINDOWS:
        keys = f"$s = New-Object -ComObject WScript.Shell; $s.SendKeys('{target}'); Start-Sleep 1; $s.SendKeys('{{ENTER}}')"
        subprocess.run(["powershell", "-NoProfile", "-Command", keys], check=True)
    else:
        subprocess.run(["xdotool", "key", "ctrl+a"], check=True)
        subprocess.run(["xdotool", "type", "--delay", "20", str(target)], check=True)
        subprocess.run(["xdotool", "key", "Return"], check=True)
    for _ in range(40):
        if target.exists() and target.stat().st_size:
            break
        time.sleep(0.25)
    lines = target.read_text("utf-8-sig").strip().splitlines()
    assert len(lines) == 7 and any("exit01" in line for line in lines), lines
    print("Export CSV enregistré par la fenêtre du système")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", required=True)
    parser.add_argument("--driver", required=True)
    parser.add_argument("--log", required=True, type=Path, help="journal du moteur")
    parser.add_argument("--corpus", required=True, type=Path, help="shapefiles d'essai")
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    available = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else os.cpu_count()

    environment = {**os.environ, "TAURI_AUTOMATION": "true", "TAURI_WEBVIEW_AUTOMATION": "true"}
    driver = subprocess.Popen([args.driver, f"--port={PORT}"], env=environment)
    try:
        for _ in range(60):
            try:
                http(f"http://127.0.0.1:{PORT}/status")
                break
            except OSError:
                time.sleep(0.5)
        window = Window(args.app)
        try:
            origin = opened(window)
            print("Fenêtre ouverte sur", origin)
            refused(origin)
            print("Accès refusé hors de la fenêtre")
            budget = args.log.read_text("utf-8", errors="replace")
            # A cgroup quota may further reduce the affinity seen by the driver.
            reported = re.findall(r"\bavailable=(\d+)\b", budget)
            assert reported and 1 <= int(reported[-1]) <= available, budget[-2000:]
            available = int(reported[-1])
            automatic = max(1, min(4, available // 2))
            assert re.search(rf"workers={automatic}\b", budget), budget[-2000:]
            print(f"Réglage automatique : {automatic} threads sur {available}")
            # La pointe déplace la pression d'entrée : le point vient d'IPOPT.
            nomination(window, "Charger le jour", "exit03", "20,9301")
            nomination(window, "Charger la pointe", "exit01", "0,27679")
            window.shot(args.out / "nomination.png")
            shapefiles(window, args.corpus)
            save_csv(window, (args.out / "points.csv").resolve())
            window.js("localStorage.setItem('essai', 'conserve')")

            window.click("Réglages")
            window.see(f"sur {available}")
            window.shot(args.out / "reglages.png")
            window.click("Automatique")
            window.until("champ", """
              const field = document.querySelector('input[type=number]');
              if (!field || Number(field.max) !== arguments[0]) return false;
              Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(field, '1');
              field.dispatchEvent(new Event('input', { bubbles: true }));
              return true;""", automatic)
            window.click("Appliquer et redémarrer le moteur")
            window.click("Redémarrer", ".q-dialog button")
            for _ in range(120):
                if re.search(r"workers=1\b", args.log.read_text("utf-8", errors="replace")[len(budget):]):
                    break
                time.sleep(0.25)
            else:
                raise AssertionError("nouveau maximum absent du journal")
            window.until("retour à l'accueil", "return location.pathname === '/' && document.readyState === 'complete'")
            assert opened(window) == origin, "le port doit rester stable"
            print("Maximum ramené à 1 thread, moteur redémarré sur le même port")
            nomination(window, "Charger la pointe", "exit01", "0,27679")
        except Exception:
            try:
                window.shot(args.out / "echec.png")
            except Exception as error:  # la fenêtre peut avoir disparu
                print("capture impossible", error)
            raise
        window.close()
        stopped(origin)
        print("Moteur arrêté avec la fenêtre")

        window = Window(args.app)
        assert opened(window) == origin
        assert window.js("return localStorage.getItem('essai')") == "conserve"
        window.click("Archives d’étude")
        window.until("études enregistrées", "return document.querySelectorAll('.study-row').length >= 2")
        print("Études et réglages retrouvés à la réouverture")
        window.close()
        stopped(origin)
    except Exception:
        if args.log.exists():
            print("--- journal du moteur ---", args.log.read_text("utf-8", errors="replace")[-3000:], sep="\n")
        raise
    finally:
        driver.terminate()


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    main()
