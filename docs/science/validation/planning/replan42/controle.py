"""Contrôle séparé des quatre exécutions, des états et de la décision à 24 h."""
import argparse
from copy import deepcopy
from decimal import Decimal as D, localcontext
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import sys

from mesures import SPEC, SHA, HERE, readings
sys.path.insert(0, str(HERE.parent / "actif40"))
import campagne as prior
from campagne import ref, require, c12, DAY, DT, END

require(SPEC["base_sha256"] == prior.SHA and SPEC["dt_s"] == DT, "base")
SAVE = SPEC["checkpoint_s"]
BASE, MID = SPEC["base_pa"], SPEC["actual_endpoint_pa"]
PREFIX = "9c2ed46aadeee7a1a27ac0a417414b4e1a0e51357e71823f2a850a31eacc2774"
FROZEN = "667d302b4f4c547b11526ba9537abe0485bbd465792a98adaae799869608c611"
PLANS = ("hold", "quarter")
SCHEDULE = {
    "day1": "16bb8822ac89bf6c24df853fa33cb440c075477c675610a646fe6cdbf9b9587b",
    "estimate": "b1fbff022bb6c0e65cd12f16d260067fa20baa5739cebfcaa1d90930eb889789",
    "hold": "5ce19fb2558b0290bc08e5f1aeb61b16ab8045f72cc9aa21b9d5aaf7f81f959e",
    "quarter": "f51ed2a371a890e7de5584b0cfa4338a41e213feaa805be821b64ced87bb8478",
}
GRID = {
    "day1": (0, [0, 3, 6, 9, 12, 21, 24]),
    "estimate": (SAVE, [0, 3]),
    **{p: (DAY, [0, 3, 6, 9, 12, 24]) for p in PLANS},
}


def target(trial, t):
    if t <= SAVE:
        return ref.target("quarter", t)
    if t <= DAY + 10800:
        return MID + abs(t - DAY) * (BASE - MID) / 10800
    return ref.target(trial, t - DAY)


def program(header, trial, steady_sha, steady, module):
    offset, hours = GRID[trial]
    require(header["trial"] == trial and header["offset_s"] == offset
            and header["event"] == "initial" and header["protocol_sha256"] == SHA
            and header["steady_transcript_sha256"] == steady_sha, "origine ou horloge")
    require(header["stamp"]["boundaries_sha256"] == SCHEDULE[trial], "empreinte des commandes")
    h = deepcopy(header)
    for k, expected in (("gross_j_kg", ref.PCS), ("net_j_kg", ref.PCI)):
        c12.near(h[k], expected, 1e-6, k)
    for knot, hour in zip(h["schedule"]["knots"], hours, strict=True):
        valve = knot["conditions"]["regulation"][ref.VALVE]
        require(valve[ref.SETTING] == target(trial, offset + 3600*hour), "commande")
        valve[ref.SETTING] = BASE
    solver = h["stamp"]["solver_options"]
    require(solver["relative_tolerance"] == solver["continuity_tolerance"] == 1e-12
            and solver["step_control"]["max_seconds"] == DT, "Newton ou pas")
    # Only the grid, pressure and tolerances vary from the C12 invariant controls.
    module.HOURS = hours
    h["trial"] = "hold"
    h["stamp"]["boundaries_sha256"] = module.SCHEDULES["hold"]
    solver["step_control"]["max_seconds"] = c12.DT
    solver["relative_tolerance"] = 1e-8
    module.schedule_check(h, steady)
    h["verification"] = h["stationary_verification"]
    h["station"] = h["stationary_station"]
    return h


def link(header, archive, end, sensor_sha, t):
    digest = sha256(archive).hexdigest()
    a = json.loads(archive)
    require(a["at_s"] == t and a["setpoint_pa"] == target(header["trial"], t)
            and a["steady_sha256"] == header["steady_transcript_sha256"]
            and a["readings_sha256"] == (sensor_sha if t == DAY else None)
            and header["readings_sha256"] == sensor_sha
            and header["archive_sha256"] == end["saved_archive_sha256"] == digest
            and header["initial_state_sha256"] == end["saved_state_sha256"]
            and header["pipes"] == a["state"]["pipes"], "archive ou état rompu")


def errors(truth, predicted):
    def maximum(field):
        a, b = truth[field], predicted[field]
        require(a.keys() == b.keys(), "champ incomplet")
        return max(abs(a[k]-b[k]) for k in a if k != SPEC["node"])

    return dict(max_hidden_pressure_pa=maximum("p"), max_inlet_flow_kg_s=maximum("q"),
                max_outlet_flow_kg_s=max(abs(pts[-1]["mass_flow_kg_s"] -
                    predicted["pipes"][k][-1]["mass_flow_kg_s"])
                    for k, pts in truth["pipes"].items()),
                linepack_kg=abs(truth["linepack_kg"]-predicted["linepack_kg"]))


def check_step(day, trial, row, previous, t):
    require(row["time_s"] == t and row["event"] == "sample", "pas manquant ou décalé")
    setting = target(trial, t)
    day.controls["regulation"][ref.VALVE][ref.SETTING] = setting
    stocks, r = day.observe(row, previous)
    c12.near(row["p"][SPEC["node"]], setting, c12.PA, "pression")
    require(row["modes"][ref.VALVE] == {"element": "regulator", "mode": {"pressure": "regulating"}},
            "mode du régulateur")
    ref.cost.station_rates(row["station"], c12.MASS)
    drive, = row["station"]["drives"]
    c12.near(drive["net_calorific_value_j_kg"], ref.PCI, 1e-6, "PCI")
    require(sorted(row["warnings"]) == [f"shortPipe_{i}: indeterminate lossless circulation set to zero"
                                        for i in (61, 71, 73)], "avertissement")
    r["external"] = sum(D(q) for q in row["injections"].values() if q) - D(r["fuel_kg_s"])
    return stocks, r


def fit(obs):
    x = [(row["at_s"]-SAVE)/(DAY-SAVE) for row in obs]
    slope = fsum(t*(row["pa_abs"]-BASE) for t, row in zip(x, obs))/fsum(t*t for t in x)
    step = SPEC["setting_quantum_pa"]
    endpoint = BASE + step*round(slope/step)
    residual = max(abs(BASE + t*(endpoint-BASE) - row["pa_abs"]) for t, row in zip(x, obs))
    require(endpoint == MID and residual <= SPEC["max_measurement_residual_pa"], "rampe")
    return dict(observations=len(obs), unrounded_endpoint_pa=BASE+slope,
                endpoint_pa=endpoint, max_residual_pa=residual,
                rounded_last_pa=step*round(obs[-1]["pa_abs"]/step))


def inspect(folder, steady, data):
    module = ref.reader("audit_day")
    module.DT = DT
    require(c12.base.audit(steady, data)["replays"][1]["status"] == "verified", "stationnaire")
    proof = steady.read_bytes()
    point = json.loads(proof.splitlines()[1])
    xml = module.base.read_xml(data)
    volumes = prior.volumes(data)
    with (folder / "day1.jsonl").open("rb") as stream:
        obs = readings(stream)
    sensor_raw = (folder / "mesures.json").read_bytes()
    require(obs == json.loads(sensor_raw), "mesures modifiées")
    sensor_sha = sha256(sensor_raw).hexdigest()
    executions, ends, rates, records = {}, {}, {}, {}
    inventory, pipes, saved = {}, {}, {}
    archive = {SAVE: (folder / "h21.json").read_bytes(),
               DAY: (folder / "estimate/h24.json").read_bytes()}
    for trial, (offset, hours) in GRID.items():
        directory = folder if not offset else folder / ("estimate" if offset == SAVE else "plans")
        with (directory / (trial + ".jsonl")).open("rb") as stream:
            h = json.loads(next(stream))
            norm = program(h, trial, sha256(proof).hexdigest(), point, module)
            if trial == "day1":
                day = module.Day(norm, deepcopy(point), xml)
                day.trial = "dynamic"
                inventory[0], pipes[0] = day.initial, h["pipes"]
                targets = {n: -day.controls["mass_injection_kg_s"][n]
                           for n in day.boundaries if day.nodes[n].tag.endswith("sink")}
                require(len(targets) == 129, "clients")
            else:
                source = "day1" if trial == "estimate" else "estimate"
                link(h, archive[offset], ends[source], sensor_sha, offset)
                require(h["pipes"] == pipes[offset], "profil initial modifié")
            previous = inventory[offset]
            rows = records[trial] = []
            service = rates[trial] = {node: [] for node in targets}
            digest, prefix, last_hours = sha256(), sha256(), sha256()
            count = hours[-1]*3600//DT
            for i in range(1, count+1):
                t = offset + i*DT
                raw = next(stream)
                digest.update(raw)
                if t <= 43200 or (offset == DAY and t <= DAY + 10800):
                    prefix.update(raw)
                if SAVE < t <= DAY:
                    last_hours.update(raw)
                row = json.loads(raw)
                previous, metrics = check_step(day, trial, row, previous, t)
                rows.append(metrics)
                for node, demand in targets.items():
                    value = -row["injections"].get(node, 0.)
                    c12.near(value, demand, ref.SPEC["service_step_limit_kg_s"], node)
                    service[node].append(value)
                if t in (SAVE, DAY, END):
                    key = t if not offset else trial
                    saved[key], inventory[key], pipes[key] = row, previous, row["pipes"]
            end = ends[trial] = json.loads(next(stream))
            require(not stream.read(1) and end["event"] == "complete"
                    and end["steps"] == end["stages"] == count
                    and end["rejected"] == 0 and not end["reductions"], "fin")
            if trial == "day1":
                require(c12.initial_ok(end["initial_equilibrium"], h["stamp"]["solver_options"]),
                        "équilibre initial")
                require(prefix.hexdigest() == PREFIX, "passé actif40 avant 12 h")
                require(digest.hexdigest() == FROZEN, "passé J1 modifié")
                tail = last_hours.hexdigest()
            elif trial == "estimate":
                require(digest.hexdigest() == tail, "trajectoire estimée différente")
            else:
                require(not end["initial_equilibrium"]["is_equilibrium"], "reprise stationnaire")
                if trial == "hold":
                    shared = prefix.hexdigest()
                else:
                    require(prefix.hexdigest() == shared and digest.hexdigest() !=
                            executions["hold"]["samples_sha256"], "bifurcation")
            critical = c12.critical_nomination(rows)
            executions[trial] = dict(steps=count, samples_sha256=digest.hexdigest(),
                archive_sha256=h["archive_sha256"], initial_state_sha256=h["initial_state_sha256"],
                schedule_sha256=h["stamp"]["boundaries_sha256"], init_s=h["elapsed_s"],
                integration_s=end["runtime_s"], peak_kib=end["peak_kib"],
                min_margin_pa=critical["margin_pa"], node=critical["node"], at_s=critical["t"],
                max_node_error_kg_s=max(r["node_error_kg_s"] for r in rows),
                max_cell_error_kg_s=max(r["cell_error_kg_s"] for r in rows))
    estimate = errors(saved[DAY], saved["estimate"])
    baseline = errors(saved[DAY], saved[SAVE])
    for key, value in estimate.items():
        unit = "pa" if key.endswith("_pa") else "kg_s" if key.endswith("_kg_s") else "kg"
        require(value <= SPEC["max_state_error_"+unit] and value < baseline[key], "persistance")
    report = dict(schema=SPEC["schema"], protocol_sha256=SHA, steady_sha256=sha256(proof).hexdigest(),
                  readings_sha256=sensor_sha, past_to_12h_sha256=PREFIX, past_to_27h_j2_only_sha256=shared,
                  fit=fit(obs), executions=executions, estimate=estimate, persistence=baseline,
                  hidden_pressures=len(saved[DAY]["p"])-1, inlet_flows=len(saved[DAY]["q"]),
                  outlet_flows=len(saved[DAY]["pipes"]))
    return report, records, rates, inventory, pipes, volumes, targets


def period(rows, rates, opening, previous_error, delta, targets, full):
    run = prior.totals(rows, opening, previous_error, delta)
    seconds = len(rows)*DT
    delivery = seconds*fsum(targets.values())
    error = max(abs(DT*fsum(rates[k])-seconds*q) for k, q in targets.items())
    run["max_delivery_error_per_sink_kg"] = error
    require(error <= c12.L["daily_delivery_error_kg"], "livraison")
    if full:
        prior.closure(run, delivery)
    else:
        # The cut is inside a manoeuvre. Enforce conservation, not periodicity.
        c12.near(run["delivery_kg"], delivery, c12.L["daily_delivery_error_kg"], "livraison")
        require(abs(run["balance_kg"]) <= ref.BAL and
                abs(run["balance_mwh_pcs"]) <= ref.BAL*ref.PCS/ref.J_MWH, "bilan")
        for key in ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg"):
            require(abs(run[key]) <= prior.LIMIT, key)
        c12.near(run["drive_mwh_pci"], run["fuel_kg"]*ref.PCI/ref.J_MWH,
                 ref.BAL*ref.PCI/ref.J_MWH, "énergie")
    return run


def price(accounts, premium, minimum, floor):
    a, b = accounts["hold"], accounts["quarter"]
    gain = a["net_eur"] - b["net_eur"]
    decision = ("quarter" if gain > 0 else "hold") if abs(gain) > floor else None
    gap = min(a["net_eur"], b["net_eur"]) - minimum
    require(gap >= 0, "borne dépassée")
    return dict(accounts=accounts, premium_eur_kg=premium, hold_minus_quarter_eur=gain,
                decision=decision, numerical_floor_eur=floor, lower_bound_eur=minimum,
                best_minus_lower_bound_eur=gap)


def compare(folder, steady, data):
    report, records, rates, inv, pipes, volumes, targets = inspect(folder, steady, data)
    j1 = records["day1"]
    midnight = j1[-1]["cumulative_error_kg"]
    opening = fsum(inv[0].values())
    stock = fsum(inv[DAY].values())
    report["day1"] = period(j1, rates["day1"], opening, 0,
                            prior.difference(pipes[0], pipes[DAY], volumes), targets, False)
    runs, j2, service = {}, {}, {}
    for trial in PLANS:
        all_rows = j1 + records[trial]
        slots = prior.hourly(all_rows)  # includes the exact cumulative check across the restart
        delivery = {k: rates["day1"][k] + rates[trial][k] for k in targets}
        service[trial] = rates[trial]
        whole = period(all_rows, delivery, opening, 0,
                       prior.difference(pipes[0], pipes[trial], volumes), targets, True)
        day = period(records[trial], rates[trial], stock, midnight,
                     prior.difference(pipes[DAY], pipes[trial], volumes), targets, False)
        runs[trial] = dict(full=whole, day2=day, hourly=slots)
        j2[trial] = day
    ref.check_stock(*(r["full"] for r in runs.values()))
    report.update(runs=runs, service_j2=ref.check_service(*service.values(), DT),
                  active_sinks_j2=prior.deliveries(service, {k: dict(full=v) for k, v in j2.items()}),
                  max_final_pipe_delta_kg=max(abs(q-inv["quarter"][k]) for k, q in inv["hold"].items()))
    constant = ref.economics(j2, prior.PRICES, "quarter")
    base = prior.PRICES["purchase_eur_kg"]
    extra = prior.PREMIUM["premium_eur_kg"]
    require(base == prior.PRICES["terminal_eur_kg"], "prix terminal")
    accounts = constant["accounts"]
    higher = deepcopy(accounts)
    for trial, run in runs.items():
        slots = [slot for slot in run["hourly"] if slot["premium"] and slot["start_s"] >= DAY]
        require(len(slots) == 6, "heures majorées")
        mass = fsum(s["supply_kg"] for s in slots)
        account = higher[trial]
        account.update(premium_supply_kg=mass, premium_eur=mass*extra)
        account["net_eur"] += mass*extra
        account["purchase_eur"] += mass*extra
        account["fuel_at_base_price_eur"] = account.pop("included_fuel_eur")
    # Relaxation: zero fuel, no purchase at the anchor during premium hours.
    controls = json.loads(steady.read_bytes().splitlines()[1])["controls"]
    minimum = base * (DAY * fsum(targets.values()) - ref.BAL - c12.L["daily_delivery_error_kg"])
    fixed = 21600*fsum(max(0, v-c12.MASS) for k, v in controls["mass_injection_kg_s"].items()
                       if k.startswith("source_") and k != c12.ANCHOR)
    report["economics_j2"] = {
        "tariff_sha256": prior.TARIFFS,
        "constant": price(accounts, 0., minimum, constant["numerical_floor_eur"]),
        "premium": price(higher, extra, minimum+fixed*extra, 2*ref.BAL*(base+extra)),
    }
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("folder", "steady", "data"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    with localcontext() as ctx:
        ctx.prec = 75
        result = compare(args.folder, args.steady, args.data)
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
