"""Reconstitue des volumes de référence et le PCS livré sur une grille UTC."""

import argparse
from dataclasses import dataclass
from decimal import Decimal, ROUND_CEILING, ROUND_FLOOR, localcontext
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import sys

METHOD = "gazflow-comptage-e04/v1"
JOULES_PER_KWH = 3_600_000
KELVIN = {"c0": Fraction("273.15"), "c15": Fraction("288.15"), "c20": Fraction("293.15"),
          "c25": Fraction("298.15"), "f60": Fraction("273.15") + Fraction(140, 9)}
METER_BASE = {"metering_pressure_pa_abs", "metering_temperature", "gas_basis"}
PCS_BASE = METER_BASE | {"combustion_temperature", "calorific"}
CORRECTION = ("volume_m3", "pressure_pa_abs", "temperature_k", "compression_meter", "compression_reference")
FIELDS = {*CORRECTION, "reference_volume_m3", "pcs_kwh_m3"}


class CountingError(ValueError):
    """Entrée ou rapprochement invalide dans le périmètre E04."""


def load(data):
    def object_pairs(pairs):
        value = dict(pairs)
        if len(pairs) != len(value):
            raise CountingError("clé JSON répétée")
        return value

    def reject_constant(value):
        raise CountingError(f"valeur JSON invalide ({value})")

    return json.loads(data, parse_float=Decimal, object_pairs_hook=object_pairs,
                      parse_constant=reject_constant)


def quantity(value, name, strictly_positive=False):
    if type(value) not in (int, Decimal) or not Decimal(value).is_finite():
        raise CountingError(f"quantité numérique finie requise ({name})")
    exact = Fraction(value)
    if exact < 0 or (strictly_positive and exact == 0):
        raise CountingError(f"quantité hors domaine ({name})")
    return exact


def decimal_text(value, rounding=None):
    with localcontext() as context:
        context.prec = 28
        if rounding:
            context.rounding = rounding
        return format(Decimal(value.numerator) / Decimal(value.denominator), "f")


@dataclass(frozen=True)
class Amount:
    value: Fraction
    lower: Fraction | None
    upper: Fraction | None

    def __mul__(self, other):
        known = self.lower is not None and other.lower is not None
        return Amount(self.value * other.value, self.lower * other.lower if known else None,
                      self.upper * other.upper if known else None)

    def __truediv__(self, other):
        known = self.lower is not None and other.lower is not None and other.lower > 0
        return Amount(self.value / other.value, self.lower / other.upper if known else None,
                      self.upper / other.lower if known else None)

    def __add__(self, other):
        known = self.lower is not None and other.lower is not None
        return Amount(self.value + other.value, self.lower + other.lower if known else None,
                      self.upper + other.upper if known else None)

    def report(self):
        return {"value": decimal_text(self.value),
                "lower": decimal_text(self.lower, ROUND_FLOOR) if self.lower is not None else None,
                "upper": decimal_text(self.upper, ROUND_CEILING) if self.upper is not None else None}


def exact(value):
    return Amount(value, value, value)


def display(amount):
    return amount.report() if amount is not None else None


def declared_basis(basis, fields):
    if (not isinstance(basis, dict) or set(basis) != fields or basis["gas_basis"] != "dry"
            or basis["metering_temperature"] not in KELVIN or basis["metering_temperature"] == "c25"):
        raise CountingError("base de volume sec, température et pression absolue requises")
    quantity(basis["metering_pressure_pa_abs"], "pression de référence", strictly_positive=True)
    if fields == PCS_BASE and (basis["calorific"] != "gross" or basis["combustion_temperature"] not in KELVIN):
        raise CountingError("base PCS et température de combustion requises")
    pressure = format(Decimal(basis["metering_pressure_pa_abs"]), "f")
    if "." in pressure:
        pressure = pressure.rstrip("0").rstrip(".")
    return dict(basis, metering_pressure_pa_abs=pressure)


def read_sources(sources):
    if not isinstance(sources, dict) or not sources:
        raise CountingError("registre de provenance requis")
    for identity, source in sources.items():
        if not identity.strip() or not isinstance(source, dict):
            raise CountingError("provenance de série invalide")
        kind = source.get("kind")
        fields = {"kind", "reference", "method_version"}
        if kind == "substituted":
            fields.add("reason")
        if (set(source) != fields or kind not in ("measured", "synthetic", "substituted")
                or not all(isinstance(value, str) and value.strip() for value in source.values())):
            raise CountingError(f"provenance de série incomplète ({identity})")
    return sources


def read_amount(name, observation, sources):
    if (not isinstance(observation, dict) or set(observation) != {"source", "quality", "value", "absolute_bound"}
            or observation["source"] not in sources):
        raise CountingError(f"observation ou source invalide ({name})")
    quality = observation["quality"]
    value, bound = observation["value"], observation["absolute_bound"]
    if quality == "missing" and value is None and bound is None:
        return None
    if quality == "bad" and bound is None:
        return None
    if quality not in ("good", "suspect"):
        raise CountingError(f"qualité ou valeur non exploitable mal déclarée ({name})")
    positive = name not in ("volume_m3", "reference_volume_m3")
    central = quantity(value, name, strictly_positive=positive)
    if bound is None:
        return Amount(central, None, None)
    uncertainty = quantity(bound, f"borne {name}")
    outside_domain = central < uncertainty or (positive and central == uncertainty)
    if outside_domain:
        raise CountingError(f"borne d’incertitude hors domaine ({name})")
    return Amount(central, central - uncertainty, central + uncertainty)


def interval_values(interval, basis, sources):
    observations = interval.get("observations", {})
    if not isinstance(observations, dict) or observations.keys() - FIELDS:
        raise CountingError("champs d’observation inconnus")
    amounts = {name: read_amount(name, item, sources) for name, item in observations.items()}
    meter_basis = {key: basis[key] for key in METER_BASE}
    if "reference_volume_m3" in observations:
        if observations.keys() & set(CORRECTION):
            raise CountingError("deux méthodes de volume pour le même intervalle")
        if declared_basis(interval.get("volume_basis"), METER_BASE) != meter_basis:
            raise CountingError("bases incompatibles pour le volume déjà corrigé")
        required = ("reference_volume_m3",)
        method = "volume_de_reference_declare"
    else:
        required = CORRECTION
        method = "gaz_sec_p_t_z"
    absent = [name for name in (*required, "pcs_kwh_m3") if amounts.get(name) is None]
    if "pcs_kwh_m3" in observations and declared_basis(interval.get("pcs_basis"), PCS_BASE) != basis:
        raise CountingError("bases incompatibles pour le PCS volumique")
    volume = None
    if all(amounts.get(name) is not None for name in required):
        if required == CORRECTION:
            measured, pressure, temperature, meter_z, reference_z = (amounts[name] for name in required)
            ref_pressure = exact(Fraction(basis["metering_pressure_pa_abs"]))
            ref_temperature = exact(KELVIN[basis["metering_temperature"]])
            volume = measured * pressure / ref_pressure * ref_temperature / temperature * reference_z / meter_z
        else:
            volume = amounts["reference_volume_m3"]
    pcs = amounts.get("pcs_kwh_m3")
    energy = volume * pcs if volume is not None and pcs is not None else None
    return volume, pcs, energy, method, absent


def capture_grid(grid):
    fields = {"start_utc_ms", "end_utc_ms", "step_ms"}
    if not isinstance(grid, dict) or set(grid) != fields or any(type(value) is not int for value in grid.values()):
        raise CountingError("grille UTC entière requise")
    start, end, step = grid["start_utc_ms"], grid["end_utc_ms"], grid["step_ms"]
    if step <= 0 or end <= start or (end - start) % step:
        raise CountingError("grille UTC de pas constant invalide")
    return start, end, step


def subtotal(items):
    return sum(items, exact(Fraction(0))) if items else None


def reconstruct(archive):
    if archive["schema_version"] != METHOD or not isinstance(archive["scope"], str) or not archive["scope"].strip():
        raise CountingError("schéma E04 et périmètre identifiables requis")
    basis = declared_basis(archive["basis"], PCS_BASE)
    sources = read_sources(archive["sources"])
    start, end, step = capture_grid(archive["grid"])
    slots = {}
    for interval in archive["intervals"]:
        instant, through = interval["start_utc_ms"], interval["end_utc_ms"]
        if (type(instant) is not int or type(through) is not int or not start <= instant < end
                or (instant - start) % step or through != instant + step or instant in slots):
            raise CountingError("intervalle absent de la grille, chevauché ou dupliqué")
        slots[instant] = interval
    rows, volumes, energies, paired_volumes = [], [], [], []
    for instant in range(start, end, step):
        interval = slots.get(instant, {})
        volume, pcs, energy, method, absent = interval_values(interval, basis, sources)
        observations = interval.get("observations", {})
        if volume is not None:
            volumes.append(volume)
        if energy is not None:
            energies.append(energy)
            paired_volumes.append(volume)
        rows.append({"start_utc_ms": instant, "end_utc_ms": instant + step, "method": method,
                     "status": "reconstructed" if energy is not None else "uncovered",
                     "inputs_unavailable": absent, "observations": observations,
                     "substituted_inputs": [name for name, item in sorted(observations.items())
                                            if sources[item["source"]]["kind"] == "substituted"
                                            and item["quality"] in ("good", "suspect")],
                     "reference_volume_m3": display(volume), "pcs_kwh_m3": display(pcs),
                     "gross_energy_kwh": display(energy)})
    energy_total, volume_total = subtotal(energies), subtotal(volumes)
    paired_volume = subtotal(paired_volumes)
    pcs_mean = energy_total / paired_volume if paired_volume is not None and paired_volume.value > 0 else None
    return {"method_version": METHOD, "scope": archive["scope"], "basis": basis, "grid": archive["grid"],
            "sources": sources, "intervals": rows,
            "summary": {"expected_ms": end - start, "energy_coverage_ms": len(energies) * step,
                        "volume_coverage_ms": len(volumes) * step,
                        "known_volume_m3": display(volume_total), "known_energy_kwh": display(energy_total),
                        "gross_energy_total_kwh": display(energy_total) if len(energies) == len(rows) else None,
                        "weighted_pcs_on_covered_volume_kwh_m3": display(pcs_mean)}}


def compare_c04(report, reference):
    if reference["schema_version"] != "gazflow-comptage-c04-reference/v1":
        raise CountingError("schéma de référence C04 invalide")
    start, end = reference["start_utc_ms"], reference["end_utc_ms"]
    if type(start) is not int or type(end) is not int or start >= end:
        raise CountingError("fenêtre UTC de référence C04 invalide")
    source = reference["source"]
    if not isinstance(source, str) or not source.strip():
        raise CountingError("provenance de la référence C04 requise")
    audit = reference["audit"]
    c04_basis = dict(audit["basis"], gas_basis=reference["gas_basis"], calorific="gross")
    c04_basis = declared_basis(c04_basis, PCS_BASE)
    grid, summary = report["grid"], report["summary"]
    result = {"status": "incompatible", "source": source, "reasons": []}
    if reference["scope"] != report["scope"]:
        result["reasons"].append("different_scope")
    if (start != grid["start_utc_ms"] or end != grid["end_utc_ms"]
            or abs(quantity(audit["duration_s"], "durée C04") - Fraction(summary["expected_ms"], 1000))
            > Fraction(1, 1_000_000)):
        result["reasons"].append("different_interval")
    if c04_basis != report["basis"]:
        result["reasons"].append("different_basis")
    if summary["gross_energy_total_kwh"] is None:
        result["reasons"].append("incomplete_reconstruction")
    delivery = audit["deliveries"].get(reference["scope"])
    if delivery is None:
        result["reasons"].append("no_c04_delivery")
    if result["reasons"]:
        return result

    energy = quantity(delivery["gross_energy_j"], "énergie C04") / JOULES_PER_KWH
    volume = delivery["reference_volume_m3"]
    result.update(status="compared", c04_energy_kwh=decimal_text(energy),
                  energy_delta_kwh=decimal_text(Fraction(summary["gross_energy_total_kwh"]["value"]) - energy),
                  volume_delta_m3=None)
    if volume is not None:
        difference = Fraction(summary["known_volume_m3"]["value"]) - quantity(volume, "volume C04")
        result["volume_delta_m3"] = decimal_text(difference)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--c04", type=Path, help="audit C04 et métadonnées de rapprochement")
    args = parser.parse_args()
    try:
        raw = args.archive.read_bytes()
        report = reconstruct(load(raw))
        report["input_sha256"] = sha256(raw).hexdigest()
        if args.c04:
            reference = args.c04.read_bytes()
            report["c04"] = compare_c04(report, load(reference))
            report["c04"]["input_sha256"] = sha256(reference).hexdigest()
        print(json.dumps(report, ensure_ascii=False, sort_keys=True, default=str))
    except (OSError, ValueError, TypeError, KeyError) as error:
        print(f"Comptage E04 : {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
