"""Compare les sorties Rust E03 aux reconstructions GERG indépendantes en SI."""

import argparse
from hashlib import sha256
import json
from math import cosh, exp, fsum, isfinite, sinh, sqrt, ulp
from pathlib import Path
import re
import tarfile

from precision import controle
from sources import CO2_HEADER, carbon_dioxide, read_carbon_dioxide


H2 = "h2_density"
CO2 = "co2_sound_speed"
THERMOML_SHA = "8a6f64845df966b3fd0e05d8a92e0de61f32945686bac6276c55457df2c10723"
CO2_CSV_SHA = "4b8b6faa103e9ebb4bc5b2c91d6495a90d0ce07ad7ac4e0b5174927961022fb4"
# Demi-unité de la dernière décimale des écarts relatifs du journal E03.
LOG_RESOLUTION = 0.5e-9
RECORD = re.compile(r"^(?:test [a-z0-9_]+ \.\.\. )?E03_(SOURCE|POINT) (.*)$")
STATE_FIELDS = ("temperature_k", "pressure_pa_abs", "measured", "expanded_uncertainty")
need = controle.need


def reconstruct_co2(table):
    """Dérive la célérité isentropique de la loi du corps pur, en unités SI."""
    mass, tc, dc, coefficients = controle.pure_parameters(table, 3)
    need((mass, tc, dc) == (44.0095, 304.1282, 10.624978698) and len(coefficients) == 22,
         "Paramètres réducteurs du CO₂")
    ideal, temperatures = table("N0I")[3], table("TH0I")[3]
    r = table("RGERG") / (mass / 1000)
    rho_reducing = dc * mass

    def speed(t, p):
        need(260 <= t <= 350 and 1e5 <= p <= 1.1e6, "CO₂ hors plage E03")
        rt = r * t
        terms = [(a * (tc / t) ** b, d, b, c) for a, d, b, c in coefficients]

        def residual(rho):
            delta = rho / rho_reducing
            for a, d, b, c in terms:
                k = delta ** c if c else 0.
                yield a * delta ** d * exp(-k), d - c * k, c * c * k, b

        def pressure(rho):
            return rho * rt * (1 + fsum(f * q for f, q, _, _ in residual(rho)))

        rho = controle.bisect_density(pressure, p, 2 * p / rt)
        at_root = list(residual(rho))
        # A = (∂p/∂ρ)_T / (RT), B = (∂p/∂T)_ρ / (ρR), C = cv/R.
        a = 1 + fsum(f * (q * (q + 1) - curvature) for f, q, curvature, _ in at_root)
        b = 1 + fsum(f * q * (1 - exponent) for f, q, _, exponent in at_root)
        ideal_cv = ideal[3] + fsum(
            ideal[i] * ((temperatures[i] / t) / function(temperatures[i] / t)) ** 2
            for i, function in enumerate((sinh, cosh, sinh, cosh), 4)
        )
        cv = ideal_cv - fsum(f * exponent * (exponent - 1) for f, _, _, exponent in at_root)
        need(a > 0 and cv > 0, "État CO₂ instable")
        return sqrt(rt * (a + b * b / cv))

    return speed


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        need(key not in result, f"Champ JSON répété, {key}")
        result[key] = value
    return result


def read_lab_log(text, expected_sources):
    sources = {}
    points = {series: {} for series in expected_sources}
    for line in text.splitlines():
        match = RECORD.match(line)
        if match is None:
            continue
        kind, payload = match.groups()
        row = json.loads(payload, object_pairs_hook=unique_fields)
        series = row["series"]
        need(series in expected_sources, "Série Rust inconnue")
        if kind == "SOURCE":
            need(series not in sources and row == expected_sources[series], f"Source Rust divergente, {series}")
            sources[series] = row
        else:
            index = row["observation"]
            need(type(index) is int and index not in points[series], f"Indice Rust invalide ou répété, {series}")
            points[series][index] = row
    need(sources.keys() == expected_sources.keys(), "Source Rust absente")
    for series, rows in points.items():
        need(rows.keys() == set(range(1, sources[series]["count"] + 1)), f"Couverture Rust incomplète, {series}")
    return points


def compare_row(row, reference):
    t, p, measured, u, reconstructed = reference
    actual = row["calculated"]
    need(all(type(row[k]) in (int, float) and isfinite(row[k]) and row[k] > 0
             for k in (*STATE_FIELDS, "calculated")), "Valeur Rust invalide")
    # La conversion décimale directe et celle d'un f64 déjà arrondi peuvent
    # différer d'une unité de représentation sur la pression ou l'incertitude.
    need(row["temperature_k"] == t and row["measured"] == measured
         and abs(row["pressure_pa_abs"] - p) <= ulp(p)
         and abs(row["expanded_uncertainty"] - u) <= ulp(u),
         f"État, mesure ou incertitude divergente, {row['series']} {row['observation']}")
    rust_error = (actual - measured) / measured
    reconstructed_error = (reconstructed - measured) / measured
    delta = actual - reconstructed
    rust_outside = abs(actual - measured) > u
    reconstructed_outside = abs(reconstructed - measured) > u
    rust_pass = abs(rust_error) <= controle.LIMIT
    reconstructed_pass = abs(reconstructed_error) <= controle.LIMIT
    return {**row, "reference_pressure_pa_abs": p, "reference_expanded_uncertainty": u,
            "reconstructed": reconstructed, "rust_minus_reconstructed": delta,
            "rust_error_relative": rust_error, "reconstructed_error_relative": reconstructed_error,
            "rust_outside_U": rust_outside, "reconstructed_outside_U": reconstructed_outside,
            "non_regression_pass": rust_pass and reconstructed_pass,
            "agreement": abs(delta) / measured <= LOG_RESOLUTION and rust_outside == reconstructed_outside
                         and rust_pass == reconstructed_pass}


def compare_series(points, reference):
    observations = [compare_row(points[i], row) for i, row in enumerate(reference, 1)]
    return dict(observations=observations,
                disagreements=[row["observation"] for row in observations if not row["agreement"]],
                rust_outside_U=[row["observation"] for row in observations if row["rust_outside_U"]],
                non_regression_failures=[row["observation"] for row in observations if not row["non_regression_pass"]],
                max_absolute_difference=max(abs(row["rust_minus_reconstructed"]) for row in observations),
                max_relative_difference=max(abs(row["rust_minus_reconstructed"]) / row["measured"]
                                            for row in observations))


def audit(crate, article, thermoml, journal):
    h2 = controle.audit(controle.read_equation(crate), article, journal)
    hydrogen = [(row["temperature_k"], row["pressure_pa_abs"], row["density_kg_m3"],
                 row["expanded_kg_m3"], row["reconstructed_gerg_kg_m3"]) for row in h2["observations"]]
    raw_co2 = thermoml.read_bytes()
    need(sha256(raw_co2).hexdigest() == THERMOML_SHA, "Empreinte ThermoML différente")
    co2_csv = (controle.E03 / "co2.csv").read_bytes()
    need(sha256(co2_csv).hexdigest() == CO2_CSV_SHA, "Empreinte du CSV CO₂ différente")
    need(carbon_dioxide(json.loads(raw_co2)).encode() == co2_csv, "Transcription ThermoML différente")
    speed = reconstruct_co2(controle.read_coefficients(crate))
    co2 = [(t, p, value, u, speed(t, p)) for t, p, value, u in read_carbon_dioxide(co2_csv.decode())]
    raw_log = journal.read_bytes()
    need(sha256(raw_log).hexdigest() == h2["evidence_sha256"]["rust_log"], "Journal Rust modifié en cours de lecture")
    text = raw_log.decode()
    co2_stats = controle.stats([(model - value) / value for _, _, value, _, model in co2],
                               sum(abs(model - value) > u for _, _, value, u, model in co2))
    controle.confirm(CO2_HEADER, co2_stats, text)
    points = read_lab_log(text, {
        H2: dict(series=H2, count=len(hydrogen), csv_sha256=controle.SHA[controle.CSV]),
        CO2: dict(series=CO2, count=len(co2), csv_sha256=CO2_CSV_SHA),
    })
    series = {H2: compare_series(points[H2], hydrogen), CO2: compare_series(points[CO2], co2)}
    passed = all(not (group["disagreements"] or group["non_regression_failures"]) for group in series.values())
    return dict(passed=passed, relative_limit=controle.LIMIT, relative_comparison_resolution=LOG_RESOLUTION,
                evidence_sha256=h2["evidence_sha256"] | {thermoml.name: THERMOML_SHA, "co2.csv": CO2_CSV_SHA},
                series=series)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--crate", required=True, type=Path)
    parser.add_argument("--h2-html", required=True, type=Path)
    parser.add_argument("--co2-json", required=True, type=Path)
    parser.add_argument("--log", required=True, type=Path)
    args = parser.parse_args()
    try:
        result = audit(args.crate, args.h2_html, args.co2_json, args.log)
    except (ValueError, TypeError, ArithmeticError, KeyError, OSError, IndexError, tarfile.TarError) as error:
        print(json.dumps(dict(passed=False, incomplete=str(error)), ensure_ascii=False))
        return 2
    print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
