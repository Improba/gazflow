"""R17. Prepare the prescribed speeds without access to passage times, then score Rust traces."""
import argparse
from hashlib import sha256
import json
from math import isclose, isfinite, pi
from pathlib import Path

HERE = Path(__file__).resolve().parent


def read(path):
    return json.loads(path.read_bytes())


def encode(obj):
    return (json.dumps(obj, sort_keys=True, indent=2, allow_nan=False) + "\n").encode()


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def prepare(data):
    fields = {"mass_inlet_kg_s", "diameter_m", "downstream_m", "outlet_m",
              "air_reference_kg_m3", "air_reference_pa", "upstream_excess_pa_approx"}
    require(set(data) == fields | {"test", "bypass_fraction"}
            and data["test"] == "Hendrix-4.7a" and data["bypass_fraction"] == 0,
            "essai différent, dérivation ou champ inattendu")
    require(all(type(data[key]) in (float, int) and isfinite(data[key]) and data[key] > 0
                for key in fields), "conditions invalides")
    diameter = data["diameter_m"]
    area = pi * diameter**2 / 4
    first = data["downstream_m"]
    second = data["outlet_m"] - first
    require(second > 0, "repères hors trajet")
    points = ["upstream", "downstream", "outlet"]
    network = {
        "nodes": [{"id": name, "kind": kind, "elevation_m": 0}
                  for name, kind in zip(points, ("entry", "interior", "exit"))],
        "edges": [{"id": name, "kind": "pipe", "from": points[i], "to": points[i+1],
                   "diameter_m": diameter, "length_m": length, "roughness_m": 0}
                  for i, (name, length) in enumerate((("first", first), ("second", second)))],
    }
    plans = []
    for mode, pressure_rise in (("reference", 0), ("upstream", data["upstream_excess_pa_approx"])):
        rho = data["air_reference_kg_m3"] * (1 + pressure_rise / data["air_reference_pa"])
        speed = data["mass_inlet_kg_s"] / (rho * area)
        plans.append({"id": mode, "network": data["test"], "plan": {
            "launch_node": points[0], "first_pipe": "first", "receiver_node": points[-1],
            "speeds": [{"until_s": 60, "speed_m_s": speed}], "observations": [],
        }})
    return {"schema": "gazflow-r17-cases/v1", "networks": {data["test"]: network}, "cases": plans}


def score(data, report, reading):
    prepared = prepare(data)
    require(report["schema"] == "gazflow-r17-report/v1" and report["model"] == "prescribed_speed_only"
            and report["cases_sha256"] == sha256(encode(prepared)).hexdigest(),
            "les entrées ou le mode de calcul diffèrent")
    x0, x1 = reading["axis_x_px"]
    t0, t1 = reading["axis_time_s"]
    start = reading["upstream_x_px"]
    require(reading["test"] == data["test"] and t1 > t0
            and x0 < start < reading["downstream_x_px"] < reading["outlet_x_px"] <= x1,
            "horloge ou ordre des repères invalide")
    scale = (t1 - t0) / (x1 - x0)
    tolerance = 2 * scale * reading["reading_sensitivity_px"]
    require(isfinite(tolerance) and tolerance > 0, "sensibilité non positive")
    result = {"reading_sensitivity_s": tolerance, "runs": {}}
    for case, run in zip(prepared["cases"], report["runs"], strict=True):
        trace = run["track"]
        require(case["id"] == run["case"] and trace["outcome"] == {"status": "received"}
                and trace["used_observations"] == [], "trajet incomplet ou modifié")
        speed = case["plan"]["speeds"][0]["speed_m_s"]
        metrics = {"speed_m_s": speed}
        for name, point in zip(("upstream", "downstream", "outlet"), trace["positions"], strict=True):
            distance = 0 if name == "upstream" else data[name + "_m"]
            require(point["node"] == name and point["distance_m"] == distance
                    and isclose(point["time_s"] * speed, distance, abs_tol=1e-10, rel_tol=0),
                    "position ou date incohérente")
            if name == "upstream":
                continue
            elapsed = (reading[name + "_x_px"] - start) * scale
            error = point["time_s"] - elapsed
            metrics[name] = {"observed_elapsed_s_approx": elapsed, "predicted_elapsed_s": point["time_s"],
                             "time_error_s": error, "within_reading_sensitivity": abs(error) <= tolerance}
            if name == "downstream":
                # The receiver ends the trajectory, so never extrapolate a position beyond it.
                require(elapsed * speed < data["outlet_m"], "position après réception")
                metrics[name]["position_error_m"] = elapsed * speed - distance
        result["runs"][case["id"]] = metrics
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--score", type=Path, help="rapport de track_pig_e02 --r17")
    args = parser.parse_args()
    inputs = read(HERE / "inputs.json")
    output = (score(inputs, read(args.score), read(HERE / "readings.json"))
              if args.score else prepare(inputs))
    print(encode(output).decode(), end="")
