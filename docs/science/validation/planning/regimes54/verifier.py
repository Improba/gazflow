"""Rejeu B de J2. Vérifier les dates, les contrôles C12 et le classement gelé."""
from copy import deepcopy
from decimal import localcontext
from hashlib import sha256
import json
from math import fsum, isfinite, ulp
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "replan50"
sys.path.insert(0, str(BASE))
from controle50 import (CUT, DT, FINE, NEWTON_SHA, PLANS, SAVE, SHA, SHA_B, Shifted, account,
                        c12, combine, decision, grid, link, operating_state, prior, program,
                        ref, require, score, source, step)

SWITCH = "controlValve_6"
# Les trois premières heures de replan50, hors colonnes de bilan. La somme
# compensée des échanges (bilan52) modifie ces colonnes sans changer les états.
BALANCE = ("net_kg", "step_error_kg", "cumulative_error_kg")
HYDRAULIC_3H = "946b6a5b558b17879accb65d16940c069a4e1d74a2ae6a80e61d4b79db1b562f"
GRIDS = {150: 300, 100: 300, 90: 450}


def reference(file, digest):
    raw = (BASE / file).read_bytes()
    require(sha256(raw).hexdigest() == digest, file)
    return json.loads(raw)


HISTORY = reference("rapport.json", "7db351981e558599ecc9fa80f8b96f1bd6e5f69aa9922d4a7f3c19497bdd8c24")
NATIVE = reference("grille.json", "fd209038267447d60f4fd69b55b33dab369127a7e8bc88de8217cdc37b859df8")


def hydraulic(row):
    """Sérialiser l'état et les échanges instantanés, sans les défauts recalculés ailleurs."""
    require(all(k in row for k in BALANCE), "colonnes de bilan")
    state = {k: v for k, v in row.items() if k not in BALANCE}
    return json.dumps(state, sort_keys=True, separators=(",", ":")).encode() + b"\n"


def calendar(dt, guard=True):
    """Construire les intervalles en parcourant les fenêtres depuis le début de J2."""
    width = GRIDS[dt]
    observed = [e["time_s"] - CUT for run in NATIVE.values() for e in run["mode_changes"]]
    stops, ends = set(), []
    for start in range(0, CUT, width):
        lower = start - width if guard else start
        active = any(lower < t <= start + width for t in observed)
        step_s = dt if active else FINE
        if active:
            stops.update(range(start, start + width + 1, step_s))
        ends.extend(range(CUT + start + step_s, CUT + start + width + 1, step_s))
    require(all(t in ends for t in range(CUT + 3600, 2 * CUT + 1, 3600)), "heure absente")
    return stops, ends


def check_ramp(a, b, x, f):
    """Vérifier toutes les commandes du point ajouté, y compris les éléments constants."""
    if isinstance(a, dict):
        require(a.keys() == b.keys() == x.keys(), "champ de commande")
        for key in a:
            check_ramp(a[key], b[key], x[key], f)
    elif isinstance(a, float):
        value = a + (b - a) * f
        require(isfinite(x) and abs(x - value) <= 4 * ulp(max(abs(a), abs(b))), "rampe modifiée")
    else:
        require(a == b == x, "commande discrète")


def original_knots(knots, stops, times):
    require([k["time_s"] for k in knots] == sorted(set(times) | stops), "calendrier")
    base = [k for k in knots if k["time_s"] in times]
    for k in knots:
        t = k["time_s"]
        if t in times:
            continue
        i = next(i for i, end in enumerate(times) if end > t)
        f = (t - times[i-1]) / (times[i] - times[i-1])
        require(k.keys() == base[i].keys() and k["transition"] == "linear", "transition")
        check_ramp(base[i-1]["conditions"], base[i]["conditions"], k["conditions"], f)
    return base


def compare_service(ends, before, after):
    require(before.keys() == after.keys() and before, "clients")
    peak = hourly = daily = 0.
    for node in before:
        slot, day = [], []
        t = CUT
        for end, x, y in zip(ends, before[node], after[node], strict=True):
            require(t < end <= 2 * CUT and (t // 3600 + 1) * 3600 >= end, "heure franchie")
            diff = abs(x - y)
            require(diff <= ref.SPEC["service_step_limit_kg_s"], f"débit à {node}, {end} s")
            peak = max(peak, diff)
            slot.append((end - t) * (x - y))
            if end % 3600 == 0:
                day.append(fsum(slot))
                hourly = max(hourly, abs(day[-1]))
                slot = []
            t = end
        require(len(day) == 24 and hourly <= ref.SPEC["service_hour_limit_kg"], "service horaire")
        daily = max(daily, abs(fsum(day)))
        require(daily <= c12.L["daily_delivery_error_kg"], "service journalier")
    return dict(exits=len(before), pairs=len(ends)*len(before), max_rate_kg_s=peak,
                max_hour_kg=hourly, max_day_kg=daily)


def regime(row):
    state = operating_state(row)
    # The residual normalization can change by one ulp between J1 and J2.
    # Check that scale separately, retaining the constraint, subject and unit.
    scale = state["compressorStation_5"]["limit"].pop("scale_si")
    require(isfinite(scale) and scale > 0, "normalisation de consigne")
    return state


def mode(day, row):
    edge = day.arcs[SWITCH]
    loss = sum(c12.number(edge, k) for k in ("pressureLossIn", "pressureLossOut")) * 1e5
    available = row["p"][edge.get("from")] - loss
    target = day.controls["regulation"][SWITCH][ref.SETTING]
    state = "wide_open" if available < target else "regulating"
    require(row["q"][SWITCH] > c12.MASS and
            row["modes"][SWITCH] == {"element": "regulator", "mode": {"pressure": state}},
            "régime incompatible avec la pression disponible")
    return state


def audit(folder, archive, steady, data, dt, guard=True):
    model = Shifted()
    stops, ends = calendar(dt, guard)
    raw = (archive / "choice.json").read_bytes()
    frozen = decision(archive / "plans")
    require(HISTORY["validated"] and HISTORY["choice_sha256"] == sha256(raw).hexdigest()
            and HISTORY["forecast_choice"] == json.loads(raw) == frozen, "décision modifiée")
    proof = steady.read_bytes()
    stamp = sha256(proof).hexdigest()
    require(stamp == HISTORY["steady_sha256"] and
            c12.base.audit(steady, data)["replays"][1]["status"] == "verified", "stationnaire")
    point = json.loads(proof.splitlines()[1])
    module = ref.reader("audit_day")
    records, rates, inv, saved, reports, executions = {}, {}, {}, {}, {}, {}
    endpoint = HISTORY["fit"]["endpoint_pa"]
    for name in ("day1", "truth", "actual_hold", "actual_quarter"):
        actual = name.startswith("actual_")
        path = folder / (name + ".jsonl") if actual else source(archive, name)
        offset, hours = grid(name)
        digest, prefix = sha256(), sha256()
        with path.open("rb") as stream:
            h = json.loads(next(stream))
            norm = deepcopy(h)
            if actual:
                knots = norm["schedule"]["knots"]
                norm["schedule"]["knots"] = original_knots(knots, stops, [3600*v for v in hours])
                times = ends
            else:
                size = DT if name == "day1" else FINE
                times = range(offset + size, offset + 3600*hours[-1] + 1, size)
            protocol = SHA_B if actual else SHA if name == "truth" else NEWTON_SHA
            control = norm["stamp"]["solver_options"]["step_control"]
            require(h["protocol_sha256"] == protocol and
                    control["max_seconds"] == (DT if name == "day1" else FINE), "options")
            control["max_seconds"] = DT
            norm["protocol_sha256"] = NEWTON_SHA
            norm = program(norm, name, stamp, point, module, endpoint, model.command, NEWTON_SHA)
            if name == "day1":
                day = module.Day(norm, deepcopy(point), module.base.read_xml(data))
                day.trial = "dynamic"
                inv["initial"] = day.initial
                saved["initial"] = h
                targets = {k: -day.controls["mass_injection_kg_s"][k]
                           for k in day.boundaries if day.nodes[k].tag.endswith("sink")}
                require(len(targets) == 129, "sorties")
                parent = "initial"
            else:
                parent, file = ("truth", "actual.json") if actual else ("day1", "h18.json")
                raw_state = (archive / parent / file).read_bytes()
                link(h, raw_state, reports[parent], None, offset, model.command(name, offset, endpoint)[0])
                require(saved[parent]["pipes"] == h["pipes"], "archive de conduites")
            previous = inv[parent]
            rows = records[name] = []
            service = rates[name] = {node: [] for node in targets}
            start = offset
            changes = []
            if actual:
                state = regime(saved[parent])
            for t in times:
                raw_row = next(stream)
                digest.update(raw_row)
                row = json.loads(raw_row)
                if actual and t - offset <= 10800:
                    prefix.update(hydraulic(row))
                module.DT = t - start
                previous, metrics = step(day, name, row, previous, t, endpoint,
                                         targets, service, model.command)
                rows.append(dict(metrics, dt=t-start))
                if actual:
                    current = regime(row)
                    position = mode(day, row)
                    if state != current:
                        require(state.keys() == current.keys() and
                                [k for k in state if state[k] != current[k]] == [SWITCH],
                                f"bascule imprévue à {t} s")
                        changes.append(dict(start_s=start-CUT, end_s=t-CUT, mode=position))
                    state = current
                start = t
            saved[name], inv[name] = row, previous
            end = reports[name] = json.loads(next(stream))
            require(not stream.read(1) and end["event"] == "complete"
                    and end["steps"] == len(times) and end["stages"] == len(times) + end["rejected"]
                    and end["rejected"] == (2 if actual else 0) and not end["reductions"], "fin de calcul")
            witness = HISTORY["executions"][name]
            if actual:
                require([e["mode"] for e in changes] == ["wide_open", "regulating"]
                        and not end["initial_equilibrium"]["is_equilibrium"], "régimes")
            else:
                require(witness["samples_sha256"] == digest.hexdigest(), "J1 différent")
            require(h["initial_state_sha256"] == witness["initial_state_sha256"], "état initial")
            require(not actual or prefix.hexdigest() == HYDRAULIC_3H, "préfixe hydraulique")
            critical = c12.critical_nomination(rows)
            executions[name] = dict(steps=len(rows), rejected=end["rejected"], changes=changes,
                samples_sha256=digest.hexdigest(), schedule_sha256=h["stamp"]["boundaries_sha256"],
                margin_pa=critical["margin_pa"], node=critical["node"], at_s=critical["t"],
                max_node_error_kg_s=max(r["node_error_kg_s"] for r in rows),
                max_cell_error_kg_s=max(r["cell_error_kg_s"] for r in rows))
    volumes = prior.volumes(data)
    failures = []

    def period(label, start, *names):
        rows = [r for k in names for r in records[k]]
        previous = records[start][-1]["cumulative_error_kg"] if start != "initial" else 0
        delta = prior.difference(saved[start]["pipes"], saved[names[-1]]["pipes"], volumes)
        result = account(rows, combine(rates, names), fsum(inv[start].values()), previous,
                         delta, targets, len(names) == 3)
        failures.extend(label + "/" + reason for reason in result["failures"])
        return result

    first = period("J1", "initial", "day1", "truth")
    full, second = {}, {}
    for plan in PLANS:
        k = "actual_" + plan
        prior.check_continuity(records["day1"] + records["truth"] + records[k])
        full[plan] = period(plan+"/48h", "initial", "day1", "truth", k)
        run = second[plan] = period(plan+"/J2", "truth", k)
        # Diagnostics only. A complete day remains subject to a single unchanged threshold.
        run["last_6h_defect_kg"] = fsum(r["step_error_kg"] for r in records[k]
                                          if r["t"] > CUT + 18*3600)
        run["premium_supply_kg"] = fsum(r["dt"]*r["supply_kg_s"] for r in records[k]
                                        if CUT+10800 < r["t"] <= CUT+32400)
    service = compare_service(ends, rates["actual_hold"], rates["actual_quarter"])
    try:
        ref.check_stock(full["hold"], full["quarter"])
    except ValueError as exc:
        failures.append(str(exc))
    return dict(local_step_s=dt, guard=guard, stops_s=sorted(stops), choice_sha256=HISTORY["choice_sha256"],
                executions=executions, day1=first, day2=second, full=full, service=service,
                failures=failures, validated=not failures,
                scoring=None if failures else [score(second["hold"], second["quarter"], item)
                                               for item in frozen["rankings"]])


if __name__ == "__main__":
    with localcontext() as ctx:
        ctx.prec = 75
        require(sys.argv[6:] in ([], ["--pilot"]), "option inconnue")
        result = audit(*map(Path, sys.argv[1:5]), int(sys.argv[5]), not sys.argv[6:])
    print(json.dumps(result, indent=2, allow_nan=False, ensure_ascii=False))
    sys.exit(0 if result["validated"] else 1)
