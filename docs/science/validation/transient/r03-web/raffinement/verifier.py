"""Rejoue le témoin R03 via le catalogue local dans un répertoire temporaire."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import check
from reference import C, SHA, L, P, references
from linear import propagation

NETWORK = "61b90bc368f95af011ddaa16482dfd502ee71052f722e3d23393f38ce6076157"
ORIGINAL = C["grids"]
ALTERNATE = [(160, 0.125), (176, 0.0625), (256, 0.03125)]
CONTROL = [(160, 0.125), (192, 0.0625), (256, 0.03125)]


def network(folder):
    script = (HERE.parents[5] / "scripts/test-r03-hydraulic.cjs").read_text()
    fixture = script.split("const fixture = `")[1].split("`;")[0]
    # The browser inserts this limit after importing the fixture.
    fixture = fixture.replace("</sink>", '<pressureMin value="2999800" unit="Pa"/></sink>')
    (folder / "dat").mkdir()
    (folder / "dat/GasLib-3.net").write_text(fixture)


def command(n, dt, close):
    threshold = C["close_below_pa" if close else "unreachable_below_pa"]
    event = dict(id="isolate", quantity=dict(kind="node_pressure", node_id="end"),
                 direction="below", threshold=threshold, time_tolerance_s=dt, delay_s=0,
                 action=dict(kind="close", element_id="gate"))
    request = dict(
        network_id="GasLib-3", delivery="batch", duration_s=C["horizon_s"],
        model_options=dict(friction="nikuradse", eos="ideal_gas"),
        solver_options=dict(integrator="tr_bdf2", step_control=dict(
            adaptive=False, min_seconds=dt/2, max_seconds=dt)),
        closure=dict(mole_fractions={"CH4": 1}, temperature_k=C["temperature_k"],
                     eos=dict(model="ideal_gas", cp_j_kg_k=C["cp_j_kg_k"],
                              specific_gas_constant_j_kg_k=C["specific_gas_constant_j_kg_k"]),
                     max_cell_length_m=L/n),
        conditional_events=[event],
        initial=dict(method="steady", conditions=dict(pressure_pa_abs=dict(source=P),
                                                     mass_injection_kg_s=dict(end=0))),
        boundary_profiles=dict(
            mass_injection_kg_s=dict(end=dict(interpolation="step", points=[dict(time_s=0, value=0)])),
            pressure_pa_abs=dict(source=dict(interpolation="linear", points=[
                dict(time_s=t, value=p) for t, p in C["source_pa"]]))))
    return dict(schema_version="gazflow-calculation/v1", kind="transient",
                network_sha256=NETWORK, request=request)


def run(binary, folder, n, dt, close):
    study = command(n, dt, close)
    process = subprocess.run([binary, "run", "-"], cwd=folder, check=True,
                             input=json.dumps(study).encode(), stdout=subprocess.PIPE)
    payload = json.loads(process.stdout)
    check.need(payload["network_sha256"] == NETWORK and payload["network_id"] == "GasLib-3",
               "réseau")
    result = payload["result"]
    check.model(result, study, n, dt)
    return result


def assess(result, dt, close, ref):
    limit = C["close_below_pa" if close else "unreachable_below_pa"]
    study = check.day(result, limit, dt, close, ref)
    check.need(study["initial_stock"]["published_ok"] is True, "stock initial")
    return study


def summary(study):
    keys = ("failures", "action_s", "accepted_steps", "restart_euler_steps", "pressure_margin_pa",
            "worst_step_relative", "signed_kg", "retained_drift_kg", "max_closed_kg_s",
            "retained_error_kg", "delay_s", "signal_100pa_s")
    return {**{k: study[k] for k in keys if k in study},
            **{name: {k: v["absolute"] for k, v in study[name].items()}
               for name in ("common", "characteristics", "acoustic")}}


def execute(binary, folder):
    network(folder)
    ref, info = references()
    cases, groups = {}, {}
    for series, grids in (("original", ORIGINAL), ("alternative", ALTERNATE), ("control", CONTROL)):
        prior, group = {}, {}
        for n, dt in grids:
            for close in (True, False):
                key = (n, dt, close)
                if key not in cases:
                    raw = run(binary, folder, n, dt, close)
                    cases[key] = assess(raw, dt, close, ref)
                    if key == (64, 0.125, True):
                        comparison = mechanism(raw)
                study = cases[key]
                row = summary(study)
                if close in prior:
                    row["refinement_failures"] = check.refinement(prior[close], study, close)
                    row["ratios"] = {k: study["common"][k]["absolute"] / v["absolute"]
                                     for k, v in prior[close]["common"].items()}
                prior[close] = study
                group[f"{n}-{'close' if close else 'open'}"] = row
        groups[series] = group
    return dict(contract_sha256=SHA, network_sha256=NETWORK, binary_sha256=sha256(binary.read_bytes()).hexdigest(),
                reference=info, folded_acoustics=comparison, cases=groups)


def mechanism(result):
    series = {s["time_s"]: s["pressure_pa_abs"]["end"] for s in result["accepted_steps"]}
    action = result["events"][0]["action_time_s"]
    output = {}
    for count in (result["restart_euler_steps"], 1):
        p = propagation(64, series, action, count)
        output[str(count)] = dict(error_at_8_pa=p[8]-check.acoustic(8)[0],
                                  error_at_6_pa=p[6]-check.acoustic(6)[0],
                                  max_difference_to_engine_pa=max(abs(series[t]-p[t]) for t in series))
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    with tempfile.TemporaryDirectory() as folder:
        result = execute(parser.parse_args().binary.resolve(), Path(folder))
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    if any(row["failures"] or row.get("refinement_failures")
           for row in result["cases"]["alternative"].values()):
        sys.exit(1)
