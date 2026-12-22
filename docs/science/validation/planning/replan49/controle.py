"""Relecture après décision des sept journaux avec les contrôles C12."""
from copy import deepcopy
from decimal import Decimal as D, localcontext
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import sys

from choix import BASE_PRICE, COMBINED_SHA, FOLLOWUP_SHA, PLANS, choose, compare
from mesures import CUT, DT, HERE, NEWTON_SHA, NODE, SAVE, SHA, SPEC, STRICT_SHA, readings, strict_spec

sys.path.insert(0, str(HERE.parent / "actif40"))
import campagne as prior
from campagne import ref, c12, require

prior.DT = DT  # Comptes actif40 intégrés sur la grille C12 de 300 s.
BASE_RAW = (HERE.parent / "replan42/protocole.json").read_bytes()
require(DT == c12.DT and SPEC["base_sha256"] == sha256(BASE_RAW).hexdigest(), "base")
HISTORICAL = json.loads(BASE_RAW)
H21 = SPEC["checkpoint_s"]
BASE = SPEC["nominal_21_pa"]
OTHER = SPEC["nominal_18_pa"]
VALVE2 = "controlValve_18"
SINK = "sink_122"
FILES = {"day1": "day1", "estimate": "estimate", "truth": "truth",
         **{p: "plans" for p in PLANS}, **{"actual_" + p: "actual" for p in PLANS}}


def fit(obs):
    require(len(obs) == 2, "deux acquisitions")
    for i, row in enumerate(obs):
        require(row["node"] == NODE and row["at_s"] == SPEC["measurement_s"][i]
                and row["at_s"] <= row["received_s"] <= CUT, "horodatage")
    x = [(row["at_s"] - H21)/(CUT - H21) for row in obs]
    slope = fsum(t*(row["pa_abs"] - BASE) for t, row in zip(x, obs))/fsum(t*t for t in x)
    end = BASE + 1000*round(slope/1000)
    residual = max(abs(BASE + t*(end-BASE) - row["pa_abs"]) for t, row in zip(x, obs))
    require(4775000 <= end <= 4825000 and residual <= 200, "rampe")
    return dict(raw_pa=BASE+slope, endpoint_pa=end, max_residual_pa=residual,
                passes_replan42_residual=residual <= HISTORICAL["max_measurement_residual_pa"])


def grid(name):
    if name == "day1":
        return 0, [0, 3, 6, 9, 12, 18]
    if name in ("estimate", "truth"):
        return SAVE, SPEC["hours_from_save"]
    return CUT, SPEC["hours_j2"]


def target(name, t, estimate):
    """Pressions des deux régulateurs et surplus de soutirage, en secondes absolues."""
    offset, hours = grid(name)
    h = (t-offset)/3600
    require(0 <= h <= hours[-1], "hors grille")
    if name == "day1":
        return ref.target("quarter", t), OTHER, 0.
    actual = name == "truth" or name.startswith("actual_")
    p, q = (SPEC["truth_21_pa"], SPEC["truth_18_pa"]) if actual else (estimate, OTHER)
    shift = SPEC["extra_sink122_j1_kg_s" if offset == SAVE else "extra_sink122_j2_kg_s"]
    i = next(i for i, end in enumerate(hours[1:]) if h <= end)
    part = (h-hours[i])/(hours[i+1]-hours[i])
    extra = shift[i] + part*(shift[i+1]-shift[i]) if actual else 0.
    if t >= CUT+10800:
        return ref.target(name.removeprefix("actual_"), t-CUT), OTHER, extra
    f = max(0., 1-abs(t-CUT)/10800)
    return BASE + f*(p-BASE), OTHER + f*(q-OTHER), extra


def program(header, name, steady_sha, point, module, estimate, command=target, protocol_sha=SHA):
    offset, hours = grid(name)
    require(header["trial"] == name and header["offset_s"] == offset
            and header["event"] == "initial" and header["protocol_sha256"] == protocol_sha
            and header["steady_transcript_sha256"] == steady_sha, "origine ou horloge")
    h = deepcopy(header)
    for k, expected in (("gross_j_kg", ref.PCS), ("net_j_kg", ref.PCI)):
        c12.near(h[k], expected, 1e-6, k)
    nominal = point["controls"]["mass_injection_kg_s"][SINK]
    for knot, hour in zip(h["schedule"]["knots"], hours, strict=True):
        p, q, extra = command(name, offset + 3600*hour, estimate)
        commands = knot["conditions"]
        valves = commands["regulation"]
        flows = commands["mass_injection_kg_s"]
        require(valves[ref.VALVE][ref.SETTING] == p and valves[VALVE2][ref.SETTING] == q
                and flows[SINK] == nominal - extra, "commande")
        valves[ref.VALVE][ref.SETTING], valves[VALVE2][ref.SETTING] = BASE, OTHER
        flows[SINK] = nominal
    solver = h["stamp"]["solver_options"]
    tolerances = strict_spec() if protocol_sha in (STRICT_SHA, FOLLOWUP_SHA, NEWTON_SHA, COMBINED_SHA) else {}
    require(solver["relative_tolerance"] == tolerances.get("relative_tolerance", 1e-12)
            and solver["continuity_tolerance"] == tolerances.get("continuity_tolerance", 1e-12)
            and solver["step_control"]["max_seconds"] == DT, "Newton ou pas")
    module.HOURS = hours
    h["trial"] = "hold"
    h["stamp"]["boundaries_sha256"] = module.SCHEDULES["hold"]
    solver["relative_tolerance"], solver["continuity_tolerance"] = 1e-8, 1e-12
    module.schedule_check(h, point)
    h["verification"] = h["stationary_verification"]
    h["station"] = h["stationary_station"]
    return h


def link(header, archive, end, sensor_sha, t, endpoint):
    a = json.loads(archive)
    require(a["at_s"] == t and a["setpoint_pa"] == endpoint
            and a["steady_sha256"] == header["steady_transcript_sha256"]
            and a["readings_sha256"] == (sensor_sha if t == CUT else None)
            and header["readings_sha256"] == sensor_sha
            and header["archive_sha256"] == end["saved_archive_sha256"] == sha256(archive).hexdigest()
            and header["initial_state_sha256"] == end["saved_state_sha256"]
            and header["pipes"] == a["state"]["pipes"], "archive ou état rompu")


def errors(truth, predicted, sensors=(NODE,)):
    def maximum(field):
        a, b = truth[field], predicted[field]
        require(a.keys() == b.keys(), "champ incomplet")
        return max(abs(a[k]-b[k]) for k in a if k not in sensors)

    return dict(max_hidden_pressure_pa=maximum("p"), max_inlet_flow_kg_s=maximum("q"),
                max_outlet_flow_kg_s=max(abs(pts[-1]["mass_flow_kg_s"] -
                    predicted["pipes"][k][-1]["mass_flow_kg_s"])
                    for k, pts in truth["pipes"].items()),
                linepack_kg=abs(truth["linepack_kg"]-predicted["linepack_kg"]))


def step(day, name, row, previous, t, estimate, targets, rates, command=target):
    require(row["time_s"] == t and row["event"] == "sample", "pas absent ou décalé")
    p, q, extra = command(name, t, estimate)
    for valve, pressure in [(ref.VALVE, p), (VALVE2, q)]:
        day.controls["regulation"][valve][ref.SETTING] = pressure
        require(row["modes"][valve] == {"element": "regulator", "mode": {"pressure": "regulating"}},
                "mode du régulateur")
    # Seul le débit contractuel de cette copie en mémoire est adapté au profil synthétique.
    for field in day.boundaries[SINK].findall("{*}flow"):
        field.set("value", str((targets[SINK] + extra)*3.6/0.82))
    stocks, r = day.observe(row, previous)
    c12.near(row["p"][NODE], p, c12.PA, "pression")
    ref.cost.station_rates(row["station"], c12.MASS)
    drive, = row["station"]["drives"]
    c12.near(drive["net_calorific_value_j_kg"], ref.PCI, 1e-6, "PCI")
    require(sorted(row["warnings"]) == [f"shortPipe_{i}: indeterminate lossless circulation set to zero"
                                        for i in (61, 71, 73)], "avertissement")
    r["external"] = sum(D(v) for v in row["injections"].values() if v) - D(r["fuel_kg_s"])
    r["pipe_flux"] = sum(D(pts[0]["mass_flow_kg_s"]) - D(pts[-1]["mass_flow_kg_s"])
                         for pts in row["pipes"].values())
    r["extra"] = extra
    for node, demand in targets.items():
        value = -row["injections"].get(node, 0.)
        c12.near(value, demand + (extra if node == SINK else 0.), ref.SPEC["service_step_limit_kg_s"], node)
        rates[node].append(value)
    return stocks, r


def inspect(folder, steady, data, first_only=False, review=None, strict=False, hold_only=False):
    schema = strict_spec()["schema"] if strict else SPEC["schema"]
    base_sha = STRICT_SHA if strict else SHA
    if review and review.name:
        first_only = True
    run = folder / review.name if review else folder
    command = review.command if review else target
    sensors = review.sensors if review else (NODE,)
    module = ref.reader("audit_day")
    require(c12.base.audit(steady, data)["replays"][1]["status"] == "verified", "stationnaire")
    proof = steady.read_bytes()
    steady_sha = sha256(proof).hexdigest()
    point = json.loads(proof.splitlines()[1])
    xml = module.base.read_xml(data)
    with (run / "truth/truth.jsonl").open("rb") as stream:
        obs = review.readings(stream) if review else readings(stream)
    sensor_raw = (run / "estimate/mesures.json").read_bytes()
    require(obs == json.loads(sensor_raw), "mesures modifiées")
    sensor_sha = sha256(sensor_raw).hexdigest()
    estimate = review.fit(obs) if review else fit(obs)
    endpoint = estimate["endpoint_pa"]
    executions, ends, rates, records, inventory, pipes, saved = {}, {}, {}, {}, {}, {}, {}
    archive = {"day1": (folder / "day1/h18.json").read_bytes(),
               "estimate": (run / "estimate/h24.json").read_bytes(),
               "truth": (run / "truth/actual.json").read_bytes()}
    for name, directory in FILES.items():
        offset, hours = grid(name)
        if (first_only and offset == CUT) or (hold_only and name == "quarter"):
            break
        parent = folder if name == "day1" else run
        protocol = review.protocol(name) if review else base_sha
        with (parent / directory / (name + ".jsonl")).open("rb") as stream:
            h = json.loads(next(stream))
            norm = program(h, name, steady_sha, point, module, endpoint, command, protocol)
            if name == "day1":
                day = module.Day(norm, deepcopy(point), xml)
                day.trial = "dynamic"
                inventory["initial"], pipes["initial"] = day.initial, h["pipes"]
                day.boundaries[SINK] = deepcopy(day.boundaries[SINK])
                targets = {n: -day.controls["mass_injection_kg_s"][n]
                           for n in day.boundaries if day.nodes[n].tag.endswith("sink")}
                require(len(targets) == 129, "clients")
                source = "initial"
            else:
                source = "day1" if offset == SAVE else "estimate" if directory == "plans" else "truth"
                sha = sensor_sha if directory in ("estimate", "plans") else None
                link(h, archive[source], ends[source], sha, offset, command(name, offset, endpoint)[0])
                require(h["pipes"] == pipes[source], "profil initial modifié")
            previous = inventory[source]
            rows = records[name] = []
            service = rates[name] = {node: [] for node in targets}
            digest, prefix = sha256(), sha256()
            count = hours[-1]*3600//DT
            for i in range(1, count+1):
                t = offset + i*DT
                raw = next(stream)
                digest.update(raw)
                if i*DT <= 10800:
                    prefix.update(raw)
                row = json.loads(raw)
                previous, metrics = step(day, name, row, previous, t, endpoint, targets, service, command)
                rows.append(metrics)
                if t == H21:
                    saved[name + "_21"] = row
            saved[name], inventory[name], pipes[name] = row, previous, row["pipes"]
            end = ends[name] = json.loads(next(stream))
            require(not stream.read(1) and end["event"] == "complete"
                    and end["steps"] == end["stages"] == count
                    and end["rejected"] == 0 and not end["reductions"], "fin")
            if name == "day1":
                require(c12.initial_ok(end["initial_equilibrium"], h["stamp"]["solver_options"]),
                        "équilibre initial")
            elif offset == CUT:
                require(not end["initial_equilibrium"]["is_equilibrium"], "reprise stationnaire")
                if name.endswith("quarter"):
                    other = executions[name.replace("quarter", "hold")]
                    require(prefix.hexdigest() == other["first_3h_sha256"]
                            and digest.hexdigest() != other["samples_sha256"], "bifurcation")
            critical = c12.critical_nomination(rows)
            executions[name] = dict(steps=count, samples_sha256=digest.hexdigest(),
                first_3h_sha256=prefix.hexdigest(), archive_sha256=h["archive_sha256"],
                initial_state_sha256=h["initial_state_sha256"],
                schedule_sha256=h["stamp"]["boundaries_sha256"], init_s=h["elapsed_s"],
                integration_s=end["runtime_s"], min_margin_pa=critical["margin_pa"],
                node=critical["node"], at_s=critical["t"],
                max_node_error_kg_s=max(r["node_error_kg_s"] for r in rows),
                max_cell_error_kg_s=max(r["cell_error_kg_s"] for r in rows))
    truth = saved["truth"]
    report = dict(schema=review.schema if review else schema,
                  protocol_sha256=review.protocol("estimate") if review else base_sha, steady_sha256=steady_sha,
                  readings_sha256=sensor_sha, fit=estimate, executions=executions,
                  hidden_pressures=len(truth["p"])-len(sensors), inlet_flows=len(truth["q"]),
                  outlet_flows=len(truth["pipes"]),
                  checkpoint_error=errors(saved["truth_21"], saved["estimate_21"], sensors),
                  midnight_errors={k: errors(truth, saved[k], sensors) for k in
                                   ("estimate", "estimate_21", "truth_21", "day1")})
    if review and review.name:
        report["midnight_errors"]["nominal_21"] = errors(truth, review.nominal, sensors)
    compared = report["midnight_errors"]
    report["linepack_kg"] = {name: row["linepack_kg"] for name, row in saved.items()
                             if name in ("estimate_21", "truth_21", "day1", "estimate", "truth")}
    report["passes_replan42_state_limits"] = {}
    report["better_than_predicted_21h_beyond_tolerance"] = {}
    for key, value in compared["estimate"].items():
        unit = "pa" if key.endswith("_pa") else "kg_s" if key.endswith("_kg_s") else "kg"
        report["passes_replan42_state_limits"][key] = value <= HISTORICAL["max_state_error_"+unit]
        report["better_than_predicted_21h_beyond_tolerance"][key] = (
            value + HISTORICAL["max_state_error_"+unit] < compared["estimate_21"][key])
    return report, records, rates, inventory, pipes, targets


def period(rows, rates, opening, previous_error, differential, targets, full):
    run = prior.totals(rows, opening, previous_error, differential)
    extra = DT*fsum(r["extra"] for r in rows)
    goal = {node: DT*len(rows)*q + (extra if node == SINK else 0.) for node, q in targets.items()}
    error = max(abs(DT*fsum(rates[k]) - q) for k, q in goal.items())
    run.update(max_delivery_error_per_sink_kg=error, extra_delivery_kg=extra)
    ports = DT*sum(r["pipe_flux"] for r in rows)
    external = DT*sum(r["external"] for r in rows)
    run.update(cell_defect_kg=float(differential-ports), node_defect_kg=float(ports-external),
               solver_minus_independent_kg=run["solver_balance_kg"]-run["independent_defect_kg"])
    failures = []
    for key in ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg"):
        if abs(run[key]) > prior.LIMIT:
            failures.append(key)
    try:
        require(error <= c12.L["daily_delivery_error_kg"], "livraison par sortie")
        c12.near(run["delivery_kg"], fsum(goal.values()), c12.L["daily_delivery_error_kg"], "livraison")
        require(abs(run["balance_kg"]) <= ref.BAL and
                abs(run["balance_mwh_pcs"]) <= ref.BAL*ref.PCS/ref.J_MWH, "bilan")
        c12.near(run["drive_mwh_pci"], run["fuel_kg"]*ref.PCI/ref.J_MWH,
                 ref.BAL*ref.PCI/ref.J_MWH, "énergie")
        if full:
            c12.near(run["change_kg"], 0, c12.L["terminal_inventory_delta_kg"], "stock terminal")
    except ValueError as exc:
        failures.append(str(exc))
    run["failures"] = failures
    return run


def combine(rates, keys):
    return {k: [q for name in keys for q in rates[name][k]] for k in rates["day1"]}


def outcome(account, premium):
    return (BASE_PRICE*(account["supply_kg"] - account["change_kg"])
            + premium*account["premium_supply_kg"])


def score(a, b, choice):
    price = choice["premium_eur_kg"]
    actual = compare(a, b, price)
    delta = outcome(a, price) - outcome(b, price)
    floor = actual["numerical_floor_eur"]
    c12.near(delta, actual["hold_minus_quarter_eur"], floor, "achats et combustible")
    plans = {"nominal": choice["nominal"], "minimax": choice["minimax"],
             "yesterday": "quarter", "hold": "hold"}
    costs = {"hold": outcome(a, price), "quarter": outcome(b, price)}
    actual.update(net_cost_eur=costs, actual_purchase_difference_eur=delta,
                  regrets_eur={k: costs[v]-min(costs.values()) if v else None
                               for k, v in plans.items()})
    return actual


def audit(folder, steady, data, strict=False, review=None):
    raw = (folder / "choice.json").read_bytes()
    frozen = choose(folder / "plans")
    require(frozen == json.loads(raw), "décision modifiée")
    report, records, rates, inv, pipes, targets = inspect(folder, steady, data, strict=strict, review=review)
    report.update(choice_sha256=sha256(raw).hexdigest(), forecast_choice=frozen, failures=[])
    volumes = prior.volumes(data)
    opening = fsum(inv["initial"].values())
    for label, source, prefix in [("forecast", "estimate", ""), ("actual", "truth", "actual_")]:
        j1_keys = ["day1", source]
        j1 = records["day1"] + records[source]
        midnight = j1[-1]["cumulative_error_kg"]
        stock = fsum(inv[source].values())
        first = period(j1, combine(rates, j1_keys), opening, 0,
                       prior.difference(pipes["initial"], pipes[source], volumes), targets, False)
        runs, full = {}, {}
        report["failures"] += [f"{label}/J1/{k}" for k in first["failures"]]
        for plan in PLANS:
            name = prefix + plan
            all_rows = j1 + records[name]
            slots = prior.hourly(all_rows)
            full[plan] = period(all_rows, combine(rates, j1_keys+[name]), opening, 0,
                                prior.difference(pipes["initial"], pipes[name], volumes), targets, True)
            run = runs[plan] = period(records[name], rates[name], stock, midnight,
                                     prior.difference(pipes[source], pipes[name], volumes), targets, False)
            window = [s for s in slots if s["premium"] and s["start_s"] >= CUT]
            require(len(window) == 6, "créneau majoré")
            run["premium_supply_kg"] = fsum(s["supply_kg"] for s in window)
            last = records[name][-1]
            run["last_step_kg"] = dict(solver=last["step_error_kg"],
                                       external=float(DT*last["external"]),
                                       pipe_flux=float(DT*last["pipe_flux"]))
            if label == "forecast":
                for key in ("fuel_kg", "premium_supply_kg"):
                    c12.near(run[key], frozen["forecast"][plan][key], ref.BAL, key)
            for period_name, account in [("J2", run), ("48h", full[plan])]:
                report["failures"] += [f"{name}/{period_name}/{k}" for k in account["failures"]]
        a, b = [prefix + p for p in PLANS]
        service = ref.check_service(rates[a], rates[b], DT)
        try:
            ref.check_stock(full["hold"], full["quarter"])
        except ValueError as exc:
            report["failures"].append(f"{label}/48h/{exc}")
        report[label] = dict(day1=first, day2=runs, full=full, service_j2=service,
                             max_final_pipe_delta_kg=max(abs(q-inv[b][k]) for k, q in inv[a].items()))
        hold, quarter = runs.values()
        report[label]["cost_diagnostics"] = [
            dict(premium_eur_kg=price,
                 hold_minus_quarter_eur=outcome(hold, price)-outcome(quarter, price),
                 observed_balance_effect_bound_eur=BASE_PRICE*fsum(abs(row["balance_kg"])
                                                                   for row in runs.values()))
            for price in SPEC["premium_eur_kg"]]
    report["validated"] = not report["failures"]
    report["scoring"] = ([score(*report["actual"]["day2"].values(), item)
                          for item in frozen["rankings"]] if report["validated"] else None)
    return report


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        if sys.argv[1] == "--j1":
            result, *_ = inspect(*map(Path, sys.argv[2:]), first_only=True)
            print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
            sys.exit(0)
        strict = sys.argv[1] == "--strict"
        result = audit(*map(Path, sys.argv[2:] if strict else sys.argv[1:]), strict=strict)
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if result["validated"] else 1)
