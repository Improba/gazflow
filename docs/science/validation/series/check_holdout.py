"""Contrôle préalable à toute comparaison de réseau instrumenté. Aucune interpolation."""
import argparse
from datetime import datetime
import json
from pathlib import Path
import sys
from urllib.parse import urlsplit

from compare_series import InvalidSeries, digest, file_hash, finite, require, text

UNITS = {"pressure_pa_abs": "Pa_abs", "mass_flow_kg_s": "kg/s", "temperature_k": "K",
         "command": None, "linepack_kg": "kg", "power_w": "W", "x_h2": "mol/mol"}
REQUIRED = {"pressure_pa_abs", "mass_flow_kg_s", "temperature_k"}


def unique(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "Clé JSON dupliquée")
        result[key] = value
    return result


def channel_key(row):
    require(isinstance(row, dict) and text(row.get("object_id")) and text(row.get("quantity")),
            "Point ou grandeur absent")
    return row["object_id"], row["quantity"]


def inspect(manifest, geometry, signals):
    """Sépare les données admises aux trois usages et vérifie le contrat déclaré."""
    m = manifest
    require(isinstance(m, dict) and m.get("schema") == "gazflow-network-holdout/1",
            "Contrat de réseau inconnu")
    require(m.get("kind") in ("constructed", "instrumented_network"), "Provenance absente")
    require(all(text(m.get(k)) for k in ("source", "license", "version", "origin_utc")),
            "Provenance, licence ou origine incomplète")
    source = urlsplit(m["source"])
    require(source.scheme == "https" and source.hostname, "URL publique HTTPS requise")
    try:
        datetime.strptime(m["origin_utc"], "%Y-%m-%dT%H:%M:%SZ")
    except ValueError as exc:
        raise InvalidSeries("Origine temporelle UTC incorrecte") from exc
    for name, path in (("geometry", geometry), ("signals", signals)):
        stamp = m.get(name + "_sha256")
        require(digest(stamp) and path.stat().st_size and file_hash(path) == stamp,
                "Fichier absent ou modifié " + name)
    require(m["geometry_sha256"] != m["signals_sha256"], "Géométrie confondue avec les séries")
    step = m.get("step_s")
    require(type(step) is int and step > 0, "Pas entier en secondes requis")
    windows = []
    for field in ("calibration", "validation"):
        span = m.get(field)
        require(isinstance(span, list) and len(span) == 2 and
                all(type(t) is int and t >= 0 and t % step == 0 for t in span)
                and span[0] <= span[1], "Fenêtre hors grille")
        windows.append(range(span[0], span[1] + step, step))
    training, test = windows
    require(training[-1] < test[0], "Fuite temporelle entre réglage et validation")
    require(isinstance(m.get("channels"), list), "Canaux non déclarés")
    roles = {}
    for channel in m["channels"]:
        key = channel_key(channel)
        _, q = key
        require(key not in roles and q in UNITS, "Canal inconnu ou dupliqué")
        require(channel.get("role") in ("input", "predicted"), "Rôle indéterminé")
        if q == "command":
            require(channel["role"] == "input" and channel.get("unit") in ("1", "Pa_abs", "kg/s", "W"),
                    "Consigne ou unité inconnue")
        else:
            require(channel.get("unit") == UNITS[q], "Unité incompatible")
        require(finite(channel.get("uncertainty")) and channel["uncertainty"] > 0,
                "Incertitude positive requise dans l’unité du canal")
        roles[key] = channel["role"]
    require(REQUIRED <= {q for (_, q), role in roles.items() if role == "predicted"}
            and any(q == "command" for _, q in roles), "Mesures non prescrites ou commandes absentes")
    records = json.loads(signals.read_bytes(), object_pairs_hook=unique)
    require(isinstance(records, list), "Table de mesures attendue")
    result = {"calibration": [], "validation_inputs": [], "withheld": [],
              "physical_validation": "review_required" if m["kind"] == "instrumented_network"
              else "not_assessed"}
    seen = set()
    for record in records:
        key = channel_key(record)
        require(set(record) == {"object_id", "quantity", "quality", "value", "t_s"},
                "Colonnes de mesure ambiguës")
        t, value = record["t_s"], record["value"]
        require(type(t) is int and (t in training or t in test), "Horodatage hors des fenêtres")
        require(key in roles and (t, key) not in seen, "Mesure inconnue ou dupliquée")
        require(record["quality"] == "good" and finite(value), "Valeur absente ou douteuse")
        if key[1] in ("pressure_pa_abs", "temperature_k"):
            require(value > 0, "Pression ou température absolue invalide")
        elif key[1] == "x_h2":
            require(0 <= value <= 1, "Fraction hors domaine")
        elif key[1] == "linepack_kg":
            require(value >= 0, "Inventaire négatif")
        seen.add((t, key))
        group = "calibration" if t in training else (
            "validation_inputs" if roles[key] == "input" else "withheld")
        result[group].append(record)
    require(len(seen) == len(roles) * (len(training) + len(test)), "Grille incomplète")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("manifest", "geometry", "signals", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    try:
        manifest = json.loads(args.manifest.read_bytes(), object_pairs_hook=unique)
        report = inspect(manifest, args.geometry, args.signals)
        args.output.mkdir()
        summary = {"physical_validation": report.pop("physical_validation"),
                   "manifest_sha256": file_hash(args.manifest), "kind": manifest["kind"]}
        for name, records in report.items():
            dest = args.output / (name + ".json")
            dest.write_text(json.dumps(records, sort_keys=True, allow_nan=False) + "\n")
            summary[name] = {"n": len(records), "sha256": file_hash(dest)}
        print(json.dumps(summary, indent=2))
    except (OSError, ValueError, OverflowError) as err:
        print(err, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
