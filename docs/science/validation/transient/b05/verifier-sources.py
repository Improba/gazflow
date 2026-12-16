"""Contrôle les pièces publiques B05, hors ligne ou depuis leurs URL figées."""

import argparse
import csv
import gzip
import hashlib
import io
import json
import math
from pathlib import Path
from urllib.request import urlopen
import xml.etree.ElementTree as ET


def tag(node):
    return node.tag.rsplit("}", 1)[-1]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def inspect_xml(raw, source):
    xml = gzip.decompress(raw)
    root = ET.fromstring(xml)
    metadata = {tag(child): child for child in root.find("{*}metadata")}
    require(metadata["network"].text == f"GasLib-{source['network']}.net", "Réseau incohérent")
    sound = metadata["speedOfSound"]
    require(sound.attrib == {"value": "340", "unit": "m_per_s"}, "Célérité incohérente")
    details = {
        "date": metadata["date"].text,
        "version": metadata["version"].text,
        "sha256_xml": digest(xml),
    }
    nodes = root.find("{*}nodes")
    values_at_zero = {}
    if source["kind"] == "bc":
        require(tag(root) == "boundarydata", "Conditions de frontière attendues")
        require(metadata["timeInterval"].attrib == {"start": "0", "end": "86400", "unit": "s"},
                "Horizon différent de 24 h")
        expected_grid = list(range(0, 86401, 60))
        entries = exits = 0
        for node in nodes:
            rows = list(node)
            signal = tag(rows[0][1])
            unit = {"massflow": "kg_per_s", "pressure": "bar"}[signal]
            times, values = [], []
            for item in rows:
                time, value = list(item)
                require(tag(time) == "time" and time.get("unit") == "s", "Temps de frontière invalide")
                require(tag(value) == signal and value.get("unit") == unit, "Unité de frontière invalide")
                times.append(float(time.get("value")))
                values.append(float(value.get("value")))
            require(all(map(math.isfinite, values)), "Frontière non finie")
            if signal == "massflow":
                require(times == expected_grid and max(values) < 0, "Soutirage incomplet ou positif")
                exits += 1
            else:
                require(times == [0, 86400] and values[0] == values[1] and values[0] > 0,
                        "Pression d'entrée attendue constante")
                entries += 1
            values_at_zero[(node.get("id"), signal)] = values[0]
        require((entries, exits) == (3, {11: 3, 40: 29}[source["network"]]),
                "Nombre de conditions de frontière incohérent")
        details.update(entrees_a_pression_constante=entries, soutirages=exits,
                       instants_par_soutirage=len(expected_grid), dernier_t_s=expected_grid[-1])
    else:
        require(tag(root) == "initialdata" and root.find(".//{*}time") is None,
                "Un seul instant initial attendu")
        require(len(nodes) == source["network"], "Nombre de nœuds initiaux incohérent")
        for node in nodes:
            for value in node.find("{*}nodedata"):
                signal = tag(value)
                require(value.get("unit") == {"massflow": "kg_per_s", "pressure": "bar"}[signal],
                        "Unité d'état initial incohérente")
                values_at_zero[(node.get("id"), signal)] = float(value.get("value"))
        details.update(
            noeuds=len(nodes), objets=len(root.find("{*}edges")),
            points_spatiaux=len(root.findall(".//{*}space")),
            modele=metadata["pipemodel"].text if "pipemodel" in metadata else None,
        )
    return details, values_at_zero


def inspect_optimisation(raw, network):
    reader = csv.DictReader(io.StringIO(raw.decode("utf-8-sig"), newline=""))
    rows = list(reader)
    require({"Network", "Time", "Objective", "piter", "aiter", "error_p", "error_q"} <= set(reader.fieldnames),
            "Table de résultats PADM inattendue")
    require(len(rows) == {11: 44, 40: 28}[network]
            and all(row["Network"] == f"GasLib-{network}" for row in rows), "Lignes PADM incohérentes")
    return {"lignes_statistiques": len(rows), "colonnes": reader.fieldnames}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--files", type=Path, help="Dossier contenant les pièces de sources.json")
    source.add_argument("--fetch", action="store_true", help="Récupérer les pièces en mémoire depuis les URL figées")
    parser.add_argument("--save-to", type=Path, help="Conserver les six pièces contrôlées dans un nouveau dossier")
    args = parser.parse_args()
    checked = {}
    inventory = json.loads(Path(__file__).with_name("sources.json").read_text(encoding="utf-8"))
    results = {}
    boundaries = {}
    initial = {}
    for item in inventory["files"]:
        if args.fetch:
            with urlopen(item["url"], timeout=30) as reply:
                raw = reply.read(item["bytes"] + 1)
        else:
            raw = (args.files / item["file"]).read_bytes()
        require(len(raw) == item["bytes"] and digest(raw) == item["sha256"],
                f"Empreinte source différente : {item['file']}")
        if item["kind"] == "optimisation":
            details = inspect_optimisation(raw, item["network"])
        else:
            details, at_zero = inspect_xml(raw, item)
            subset = boundaries if item["kind"] == "bc" else initial
            subset[item["network"]] = at_zero
        require(Path(item["file"]).name == item["file"] and item["file"] not in checked,
                "Nom de fichier de référence invalide ou dupliqué")
        checked[item["file"]] = raw
        results[item["file"]] = details
    for network, nodes in boundaries.items():
        require(all(initial[network].get(key) == value for key, value in nodes.items()),
                f"Consignes à t=0 incompatibles avec l'état initial GasLib-{network}")
    if args.save_to:
        args.save_to.mkdir(parents=True, exist_ok=False)
        for name, data in checked.items():
            (args.save_to / name).write_bytes(data)
    print(json.dumps(results, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
