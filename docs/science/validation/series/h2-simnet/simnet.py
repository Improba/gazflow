"""H2-SimNet V2 to separate offline replay and evaluation files. No MATLAB execution."""
import argparse
import csv
from hashlib import md5, sha256
import io
import json
import math
from pathlib import Path
import statistics
import sys
import zipfile
from xml.etree import ElementTree

CHANNELS = [f"PS{i}" for i in range(1, 13)] + [f"MFS{i}" for i in range(1, 5)]
LABELS = ["label_anomaly", "Leak", "CompressorFault", "CompressorDelay",
          "leak_G3", "leak_G4", "leak_G5", "leak_G6"]
PROTOCOL = Path(__file__).with_name("protocol.json")
REFERENCE = "https://doi.org/10.5281/zenodo.17871393"
SCENARIO = "normality-scenarios/csv/normality_gest_down.csv"
ROOT = "H2-SimNet-Dataset/"


def require(condition, why):
    if not condition:
        raise ValueError(why)


def read_csv(blob, count=20000):
    rows = csv.reader(io.StringIO(blob.decode("utf-8-sig"), newline=""), strict=True)
    header = next(rows, [])
    require(header == ["Timestamp", *CHANNELS, *LABELS], "Colonnes du scénario incompatibles")
    n = 0
    for row in rows:
        require(len(row) == len(header) and float(row[0]) == n, f"Grille temporelle incorrecte à {n}")
        require(all(float(x) == 0 for x in row[17:]), f"Scénario non nominal à {n}")
        values = {k: float(v) * (1e6 if k.startswith("PS") else 1.0)
                  for k, v in zip(CHANNELS, row[1:17], strict=True)}
        require(all(math.isfinite(x) and (not k.startswith("PS") or x > 0)
                    for k, x in values.items()), f"Mesure invalide à {n}")
        yield {"t_s": n, **values}
        n += 1
    require(n == count, "Couverture incomplète")


def archive(rows, channels, sigma):
    start, stop = rows[0]["t_s"] * 1000, (rows[-1]["t_s"] + 1) * 1000
    channels = [k for k in CHANNELS if k in channels]
    return {
        "schema_version": "gazflow-measurements/v1",
        "source": "H2-SimNet V2, Senese et al., down, noisy, UTC origin synthetic",
        "window_start_utc_ms": start, "window_end_utc_ms": stop, "replay_end_utc_ms": stop,
        "sensors": [{"id": ch, "location": "gest_down/" + ch,
                     "unit": "pa_abs" if ch.startswith("PS") else "kg_s",
                     "provenance": {"kind": "open_simulation", "reference": REFERENCE,
                                    "license": "CC BY 4.0"},
                     "cadence": {"anchor_utc_ms": start, "step_ms": 1000, "grace_ms": 0}}
                    for ch in channels],
        "events": [{"id": f"{ch}-{row['t_s']}", "sensor": ch, "revision": 1,
                    "measured_utc_ms": row["t_s"] * 1000, "received_utc_ms": row["t_s"] * 1000,
                    "quality": "good", "value": row[ch], "uncertainty_stddev": sigma[ch]}
                   for row in rows for ch in channels],
    }


def split(noisy, clean, protocol):
    a, b = protocol["calibration_seconds_half_open"]
    c, d = protocol["gap_seconds_half_open"]
    e, f = protocol["evaluation_seconds_half_open"]
    hidden = set(protocol["hidden"])
    require(a == 0 and a + 1 < b == c < d == e < f == len(noisy) == len(clean),
            "Fenêtres disjointes ou couverture invalides")
    require(hidden and hidden < set(CHANNELS), "Capteurs cachés invalides")
    sigma = {ch: statistics.stdev(noisy[i][ch] - clean[i][ch] for i in range(a, b))
             for ch in CHANNELS}
    return (archive(noisy[a:b], CHANNELS, sigma),
            archive(noisy[e:f], set(CHANNELS) - hidden, sigma),
            clean[e:f])


def inspect_model(source, suffix):
    """Inspect XML block parameters in the pinned archive without evaluating scripts."""
    entry = ROOT + "MATLAB_SIMSCAPE_Simulation/normality_scenarios/normality_datasets/" + (
        f"Normal_HNetwork_gest_{suffix}.slx")
    blob = source.read(entry)
    result = {"sha256": sha256(blob).hexdigest(), "mass_flow": 0, "pressure_absolute": 0,
              "temperature": 0, "pipes": [], "pressure_sources": 0, "gas_properties": []}
    with zipfile.ZipFile(io.BytesIO(blob)) as model:
        for name in model.namelist():
            if not (name.startswith("simulink/systems/system_") and name.endswith(".xml")):
                continue
            root = ElementTree.fromstring(model.read(name))
            for block in root.iter("Block"):
                fields = {p.get("Name"): p.text for p in block.findall("InstanceData/P")}
                kind = fields.get("SourceFile", "")
                if kind == "foundation.gas.utilities.gas_properties":
                    result["gas_properties"].append({k: fields[k] for k in (
                        "gas_spec", "R", "R_unit", "Z", "cp_ref", "cp_ref_unit")})
                elif kind == "foundation.gas.elements.pipe":
                    result["pipes"].append({k: fields[k] for k in (
                        "length", "length_unit", "area", "area_unit", "roughness", "roughness_unit")})
                elif kind == "foundation.gas.sources.pressure_source":
                    result["pressure_sources"] += 1
                elif kind == "foundation.gas.sensors.pressure_temperature_sensor":
                    result["temperature"] += int(fields.get("temperature") == "true")
                    result["pressure_absolute"] += int(fields.get("reference", "").endswith(".absolute")
                        and fields.get("pressure_spec", "").endswith(".Absolute")
                        and fields.get("pressure") == "true")
                elif kind == "foundation.gas.sensors.flow_sensor":
                    result["mass_flow"] += int(fields.get("mass_flow_measure") == "true")
    return result


def convert(path, destination):
    spec = json.loads(PROTOCOL.read_bytes())
    require(path.stat().st_size == spec["bytes"], "Taille de l’archive incompatible")
    hashes = (sha256(), md5(usedforsecurity=False))
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            for digest in hashes:
                digest.update(block)
    for digest in hashes:
        require(digest.hexdigest() == spec[digest.name], "Archive modifiée")
    require(spec["scenario"] == "down" and spec["doi"] == REFERENCE, "Version incompatible")
    metadata = {"protocol_sha256": sha256(PROTOCOL.read_bytes()).hexdigest(),
                "archive_sha256": spec["sha256"], "physical_validation": "not_assessed",
                "kind": "open_simulation", "members": {}, "products": {}}
    with zipfile.ZipFile(path) as source:
        metadata["models"] = {name: inspect_model(source, name)
                              for name in ("down", "center", "up")}
        model = metadata["models"]["down"]
        require(model["mass_flow"] == 4 and model["pressure_absolute"] == 12,
                "Les voies du modèle ne correspondent pas aux grandeurs du protocole")

        def read(name):
            member = ROOT + name
            require(source.namelist().count(member) == 1, "Membre manquant ou dupliqué")
            raw = source.read(member)
            metadata["members"][member] = sha256(raw).hexdigest()
            return list(read_csv(raw))
        training, evaluation, truth = split(read(SCENARIO), read("H2-SimNet-clean/" + SCENARIO), spec)
    destination.mkdir()
    for name, result in (("calibration", training), ("observations", evaluation), ("withheld", truth)):
        payload = (json.dumps(result, sort_keys=True, separators=(",", ":"), allow_nan=False)
                   + "\n").encode()
        (destination / (name + ".json")).write_bytes(payload)
        metadata["products"][name] = {
            "sha256": sha256(payload).hexdigest(),
            "values": len(result["events"]) if name != "withheld" else len(result) * len(CHANNELS)}
    (destination / "manifest.json").write_text(json.dumps(metadata, indent=2) + "\n")
    return metadata


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    try:
        print(json.dumps(convert(args.archive, args.destination), indent=2))
    except (OSError, ValueError, csv.Error, zipfile.BadZipFile) as exc:
        sys.exit(str(exc))
