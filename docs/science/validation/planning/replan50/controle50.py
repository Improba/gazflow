"""Contrôle à deux pas de temps. L'intégration utilise chaque intervalle natif."""
from copy import deepcopy
from decimal import localcontext
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import sys

from choix50 import decision
from mesures50 import CUT, DT, FINE, HERE, SAVE, SHA, SPEC, readings
from choix import COMBINED_SHA, PLANS
from controle import (FILES, H21, HISTORICAL, NEWTON_SHA, SINK, c12, combine, errors, grid,
                      link, prior, program, ref, require, score, step)
from controle_e import operating_state
from controle_f import Combined

RAW_B = (HERE / "protocole_b.json").read_bytes()
SPEC_B = json.loads(RAW_B)
SHA_B = "92736ede7fa00de32de06fc17d6f165a407db202497e5f1c96f9246e6a137628"
require(sha256(RAW_B).hexdigest() == SHA_B and SPEC_B["base_sha256"] == SHA
        and SPEC_B["hours_j2"] == grid("actual_hold")[1], "protocole de demande")


class Shifted(Combined):
    def command(self, name, t, estimate):
        p, q, extra = super().command(name, t, estimate)
        if name.startswith("actual_"):
            h = (t-CUT)/3600
            knots = SPEC_B["hours_j2"]
            values = SPEC_B["extra_sink122_j2_kg_s"]
            i = next(i for i, end in enumerate(knots[1:]) if h <= end)
            fraction = (h-knots[i])/(knots[i+1]-knots[i])
            extra = values[i] + fraction*(values[i+1]-values[i])
        return p, q, extra


def source(folder, name):
    return folder / FILES[name] / (name + ".jsonl")


def witness(folder, name, reference):
    """Le témoin à 300 s fournit les modes, ainsi que l'état nominal à 21 h."""
    digest = sha256()
    states = {}
    with source(folder, name).open("rb") as stream:
        h = json.loads(next(stream))
        require(h["trial"] == name and h["protocol_sha256"] == NEWTON_SHA, "témoin E")
        for _ in range(reference["steps"]):
            raw = next(stream)
            digest.update(raw)
            row = json.loads(raw)
            states[row["time_s"]] = operating_state(row)
            if row["time_s"] == H21:
                states["checkpoint"] = row
        require(json.loads(next(stream))["event"] == "complete" and not stream.read(1)
                and digest.hexdigest() == reference["samples_sha256"], "témoin modifié")
    return states


def account(rows, rates, opening, previous_error, differential, targets, full):
    def integral(key):
        return fsum(r["dt"] * r[key] for r in rows)

    seconds = sum(r["dt"] for r in rows)
    require(seconds == (2 if full else 1) * CUT, "durée de période")
    extra = integral("extra")
    goals = {k: seconds*q + (extra if k == SINK else 0.) for k, q in targets.items()}
    service_error = max(abs(fsum(r["dt"]*v for r, v in zip(rows, rates[k], strict=True)) - q)
                        for k, q in goals.items())
    supply, delivery, fuel = map(integral, ("supply_kg_s", "served_kg_s", "fuel_kg_s"))
    closing = rows[-1]["stock_kg"]
    ports = sum(r["dt"]*r["pipe_flux"] for r in rows)
    external = sum(r["dt"]*r["external"] for r in rows)
    result = dict(opening_kg=opening, closing_kg=closing, change_kg=closing-opening,
                  supply_kg=supply, delivery_kg=delivery, fuel_kg=fuel,
                  extra_delivery_kg=extra, max_delivery_error_per_sink_kg=service_error,
                  balance_kg=supply-delivery-fuel-(closing-opening),
                  solver_balance_kg=rows[-1]["cumulative_error_kg"]-previous_error,
                  summed_errors_kg=fsum(r["step_error_kg"] for r in rows),
                  differential_change_kg=float(differential),
                  independent_defect_kg=float(differential-external),
                  cell_defect_kg=float(differential-ports), node_defect_kg=float(ports-external),
                  shaft_mwh=integral("shaft_w")/ref.J_MWH,
                  drive_mwh_pci=integral("power_w")/ref.J_MWH)
    for k in ("opening", "closing", "supply", "delivery", "fuel", "balance"):
        result[k+"_mwh_pcs"] = result[k+"_kg"] * ref.PCS/ref.J_MWH
    failures = result["failures"] = [
        k for k in ("solver_balance_kg", "summed_errors_kg", "independent_defect_kg")
        if abs(result[k]) > prior.LIMIT]
    try:
        require(service_error <= c12.L["daily_delivery_error_kg"], "livraison par sortie")
        c12.near(delivery, fsum(goals.values()), c12.L["daily_delivery_error_kg"], "livraison")
        require(abs(result["balance_kg"]) <= ref.BAL and
                abs(result["balance_mwh_pcs"]) <= ref.BAL*ref.PCS/ref.J_MWH, "bilan")
        c12.near(result["drive_mwh_pci"], fuel*ref.PCI/ref.J_MWH, ref.BAL*ref.PCI/ref.J_MWH, "énergie")
        if full:
            c12.near(result["change_kg"], 0, c12.L["terminal_inventory_delta_kg"], "stock terminal")
    except ValueError as exc:
        failures.append(str(exc))
    return result


def audit(folder, steady, data, e, f, shifted=False):
    coarse = json.loads((e / "verification/rapport_e.json").read_bytes())
    enriched = json.loads((f / "verification/rapport_f.json").read_bytes())
    require(coarse["validated"] and enriched["validated"]
            and coarse["protocol_sha256"] == NEWTON_SHA
            and enriched["protocol_sha256"] == COMBINED_SHA, "témoins E et F")
    proof = steady.read_bytes()
    steady_sha = sha256(proof).hexdigest()
    require(coarse["steady_sha256"] == enriched["steady_sha256"] == steady_sha
            and c12.base.audit(steady, data)["replays"][1]["status"] == "verified", "stationnaire")
    point = json.loads(proof.splitlines()[1])
    raw = (folder / "choice.json").read_bytes()
    frozen = decision(folder / "plans")
    require(json.loads(raw) == frozen, "décision modifiée")
    with source(folder, "truth").open("rb") as stream:
        obs = readings(stream)
    sensor_raw = (folder / "estimate/mesures.json").read_bytes()
    sensor_sha = sha256(sensor_raw).hexdigest()
    require(obs == json.loads(sensor_raw), "mesures modifiées")
    model = Shifted() if shifted else Combined()
    protocol = SHA_B if shifted else SHA
    schema = SPEC_B["schema"] if shifted else SPEC["schema"]
    fit = model.fit(obs)
    endpoint = fit["endpoint_pa"]
    runs, failures = {}, []
    report = dict(schema=schema, protocol_sha256=protocol, steady_sha256=steady_sha,
                  readings_sha256=sensor_sha, fit=fit, executions=runs, failures=failures,
                  choice_sha256=sha256(raw).hexdigest(), forecast_choice=frozen)
    controls = coarse["executions"]
    saved = {"nominal_21": witness(e, "estimate", controls["estimate"])["checkpoint"]}
    archives = {k: (folder / k / file).read_bytes() for k, file in
                (("day1", "h18.json"), ("truth", "actual.json"), ("estimate", "h24.json"))}
    module = ref.reader("audit_day")
    records, rates, inv, ends = {}, {}, {}, {}
    for name in FILES:
        offset, hours = grid(name)
        fine = name == "truth" or name.startswith("actual_")
        module.DT = dt = FINE if fine else DT
        count = hours[-1]*3600//dt
        before = witness(e, name, controls[name]) if fine else {}
        changes = 0
        residual = 0.
        with source(folder, name).open("rb") as stream:
            h = json.loads(next(stream))
            expected = protocol if name.startswith("actual_") else SHA if fine else model.protocol(name)
            require(h["protocol_sha256"] == expected
                    and h["stamp"]["solver_options"]["step_control"]["max_seconds"] == dt,
                    "protocole ou pas")
            # Les deux différences sont vérifiées avant d'appeler le lecteur historique.
            normalized = deepcopy(h)
            normalized["protocol_sha256"] = model.protocol(name)
            normalized["stamp"]["solver_options"]["step_control"]["max_seconds"] = DT
            norm = program(normalized, name, steady_sha, point, module, endpoint,
                           model.command, model.protocol(name))
            if name == "day1":
                day = module.Day(norm, deepcopy(point), module.base.read_xml(data))
                day.trial = "dynamic"
                inv["initial"] = day.initial
                saved["initial"] = h
                targets = {k: -day.controls["mass_injection_kg_s"][k]
                           for k in day.boundaries if day.nodes[k].tag.endswith("sink")}
                require(len(targets) == 129, "clients")
                parent = "initial"
            else:
                parent = "day1" if offset == SAVE else "truth" if fine else "estimate"
                link(h, archives[parent], ends[parent], None if fine else sensor_sha, offset,
                     model.command(name, offset, endpoint)[0])
                require(h["pipes"] == saved[parent]["pipes"], "profil initial modifié")
            previous = inv[parent]
            rows = records[name] = []
            service = rates[name] = {node: [] for node in targets}
            digest, prefix = sha256(), sha256()
            for i in range(1, count+1):
                t = offset + i*dt
                raw = next(stream)
                digest.update(raw)
                if i*dt <= 10800:
                    prefix.update(raw)
                row = json.loads(raw)
                state = operating_state(row)
                residual = max(residual, abs(row["station"]["active_limits"][0]["value_si"]))
                if fine and t % DT == 0:
                    changes += int(state != before[t])
                previous, metrics = step(day, name, row, previous, t, endpoint,
                                         targets, service, model.command)
                rows.append(dict(metrics, dt=dt))
                if t == H21:
                    saved[name + "_21"] = row
            saved[name], inv[name] = row, previous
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
                    other = runs[name.replace("quarter", "hold")]
                    require(prefix.hexdigest() == other["first_3h_sha256"]
                            and digest.hexdigest() != other["samples_sha256"], "bifurcation")
            if fine:
                changed = h["stamp"]["boundaries_sha256"] != controls[name]["schedule_sha256"]
                require(changed == (shifted and name.startswith("actual_")),
                        "commandes modifiées")
                if changes:
                    failures.append(name+"/modes")
            elif name == "day1" or sensor_sha == enriched["readings_sha256"]:
                require(digest.hexdigest() == enriched["executions"][name]["samples_sha256"],
                        "rejeu F divergent à entrées égales")
            critical = c12.critical_nomination(rows)
            runs[name] = dict(steps=count, dt_s=dt, samples_sha256=digest.hexdigest(),
                first_3h_sha256=prefix.hexdigest(), archive_sha256=h["archive_sha256"],
                initial_state_sha256=h["initial_state_sha256"],
                schedule_sha256=h["stamp"]["boundaries_sha256"], integration_s=end["runtime_s"],
                min_margin_pa=critical["margin_pa"], node=critical["node"], at_s=critical["t"],
                mode_mismatches_at_common_steps=changes if fine else None,
                max_setpoint_residual_kg_s=residual,
                max_node_error_kg_s=max(r["node_error_kg_s"] for r in rows),
                max_cell_error_kg_s=max(r["cell_error_kg_s"] for r in rows))
    truth = saved["truth"]
    compared = report["midnight_errors"] = {
        k: errors(truth, saved[k], model.sensors) for k in
        ("estimate", "estimate_21", "truth_21", "nominal_21", "day1")}
    report["linepack_kg"] = {k: saved[k]["linepack_kg"] for k in (*compared, "truth")}
    report["hidden_pressures"] = len(truth["p"])-len(model.sensors)
    report["passes_replan42_state_limits"] = {
        k: v <= HISTORICAL["max_state_error_"+("pa" if k.endswith("_pa") else
             "kg_s" if k.endswith("_kg_s") else "kg")] for k, v in compared["estimate"].items()}
    report["better_than_persistence"] = {
        k: all(compared["estimate"][q] < compared[k][q] for q in
               ("linepack_kg", "max_hidden_pressure_pa")) for k in ("nominal_21", "estimate_21")}
    volumes = prior.volumes(data)

    def period(label, start, *names):
        rows = [r for k in names for r in records[k]]
        previous = records[start][-1]["cumulative_error_kg"] if start != "initial" else 0
        delta = prior.difference(saved[start]["pipes"], saved[names[-1]]["pipes"], volumes)
        result = account(rows, combine(rates, names), fsum(inv[start].values()), previous,
                         delta, targets, len(names) == 3)
        failures.extend(label+"/"+reason for reason in result["failures"])
        return result

    for label, src, prefix, dt in (("forecast", "estimate", "", DT), ("actual", "truth", "actual_", FINE)):
        j1 = period(label+"/J1", "initial", "day1", src)
        runs2, full = {}, {}
        for plan in PLANS:
            key = prefix + plan
            prior.check_continuity(records["day1"] + records[src] + records[key])
            full[plan] = period(key+"/48h", "initial", "day1", src, key)
            run = runs2[plan] = period(key+"/J2", src, key)
            run["premium_supply_kg"] = dt*fsum(r["supply_kg_s"] for r in records[key]
                                                if CUT+10800 < r["t"] <= CUT+32400)
            if label == "forecast":
                for field in ("premium_supply_kg", "fuel_kg"):
                    c12.near(run[field], frozen["forecast"][plan][field], ref.BAL, field)
        a, b = [prefix + p for p in PLANS]
        service = ref.check_service(rates[a], rates[b], dt)
        try:
            ref.check_stock(full["hold"], full["quarter"])
        except ValueError as exc:
            failures.append(f"{label}/48h/{exc}")
        report[label] = dict(day1=j1, day2=runs2, full=full, service_j2=service)
    report["validated"] = not failures
    report["scoring"] = None if failures else [
        score(*report["actual"]["day2"].values(), item) for item in frozen["rankings"]]
    return report


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        shifted = sys.argv[1] == "--b"
        result = audit(*map(Path, sys.argv[2:] if shifted else sys.argv[1:]), shifted=shifted)
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if result["validated"] else 1)
