"""Choisir la suite du programme à 6 h, puis comparer ce choix aux réalisations."""
from copy import deepcopy
from decimal import localcontext
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "regimes54"))
import verifier as prior
import controle50

ref, require, c12, CUT = prior.ref, prior.require, prior.c12, prior.CUT
START, SPAN = CUT + 21600, 64800
PEAK, BASE, OTHER = 4825000., 4800000., 6100000.
HOURS = {"garder": (0, 3, 6, 18), "retour": (0, 3, 6, 18), "decaler": (0, 3, 6, 9, 18)}
LEVELS = {"garder": (PEAK, PEAK, BASE, BASE), "retour": (PEAK, BASE, BASE, BASE),
          "decaler": (PEAK, PEAK, PEAK, BASE, BASE)}
SURPLUS = {"annoncee": (-3.75, 5.25, 0.), "realisee": (-3.75, 5.5, 0.)}
GRIDS = {"annoncee": (100, 300), "realisee": (90, 450)}
PREMIUMS, HALF_WIDTH, PRICE = (0., 0.02, 0.018616), 0.002, 0.5
MASS_KG, STOCK_RELATIVE = 1e-4, 1e-8


def interpolate(hours, values, t):
    """Commande linéaire entre deux points. t est compté depuis 6 h, en secondes."""
    h = t / 3600
    i = next(i for i, end in enumerate(hours[1:]) if h <= end)
    return values[i] + (h - hours[i]) / (hours[i+1] - hours[i]) * (values[i+1] - values[i])


def command(plan, demand):
    extra = SURPLUS[demand] + (0.,) * (len(HOURS[plan]) - 3)
    return lambda _, t, __: (interpolate(HOURS[plan], LEVELS[plan], t - START), OTHER,
                             interpolate(HOURS[plan], extra, t - START))


def clock(demand):
    """Pas fins de 6 h à 15 h et dans la fenêtre de garde qui suit, puis 150 s."""
    step, window = GRIDS[demand]
    end = 32400 + window
    return [*range(step, end + 1, step), *range(end + 150, SPAN + 1, 150)]


def check_header(header, plan, demand, point, archive):
    raw = json.loads(archive)
    require(header["event"] == "initial" and header["trial"] == plan and header["demand"] == demand
            and header["offset_s"] == START == raw["at_s"], "programme ou départ")
    require(header["archive_sha256"] == sha256(archive).hexdigest()
            and header["pipes"] == raw["state"]["pipes"], "archive de 6 h")
    solver = header["stamp"]["solver_options"]
    require(solver["relative_tolerance"] == 2e-13 and solver["continuity_tolerance"] == 1e-14
            and solver["integrator"] == "implicit_euler" and solver["step_control"]["max_seconds"] == 150
            and header["steady_stamp"] == point["stamp"]
            and header["stamp"]["network_sha256"] == point["stamp"]["network_sha256"], "options")
    active = point["verified"]["state"]["mass_flow_kg_s"]
    nominal = deepcopy(point["controls"])
    nominal["closed_elements"] = [k for k in nominal["closed_elements"] if k in active]
    for group in ("stations", "regulation"):
        nominal[group] = {k: v for k, v in nominal[group].items() if k in active}
    nominal["mass_injection_kg_s"].pop("sink_21")
    step, window = GRIDS[demand]
    hours = HOURS[plan]
    knots = prior.original_knots(header["schedule"]["knots"], set(range(0, 32401 + window, step)),
                                 [3600*h for h in hours])
    order = command(plan, demand)
    for hour, knot in zip(hours, knots, strict=True):
        p, q, extra = order(plan, START + 3600*hour, None)
        expected = deepcopy(nominal)
        expected["regulation"][ref.VALVE][ref.SETTING] = p
        expected["regulation"]["controlValve_18"][ref.SETTING] = q
        expected["mass_injection_kg_s"][controle50.SINK] -= extra
        require(knot == dict(time_s=3600*hour, conditions=expected,
                             transition="linear" if hour else "hold"), f"commandes à {hour} h")


class Bench:
    """Lecteur C12 réglé sur le stationnaire, puis placé sur l'état contrôlé de 6 h."""

    def __init__(self, day1, continuous, archive, steady, data):
        proof = steady.read_bytes()
        require(sha256(proof).hexdigest() == prior.HISTORY["steady_sha256"], "stationnaire")
        self.point = json.loads(proof.splitlines()[1])
        self.data, self.archive = data, archive.read_bytes()
        with day1.open() as stream:
            self.day1 = json.loads(next(stream))
        self.nominal_stock = self.reader()[0].initial
        with continuous.open() as stream:
            self.opening = next(r for r in map(json.loads, stream)
                                if r["event"] == "sample" and r["time_s"] == START)
        self.volumes = prior.prior.volumes(data)

    def reader(self):
        module = ref.reader("audit_day")
        name = "day1"
        norm = prior.program(deepcopy(self.day1), name, prior.HISTORY["steady_sha256"], self.point,
                             module, prior.HISTORY["fit"]["endpoint_pa"], prior.Shifted().command,
                             prior.NEWTON_SHA)
        day = module.Day(norm, deepcopy(self.point), module.base.read_xml(self.data))
        day.trial = "dynamic"
        return day, module

    def replay(self, path, plan, demand):
        day, module = self.reader()
        targets = {k: -day.controls["mass_injection_kg_s"][k]
                   for k in day.boundaries if day.nodes[k].tag.endswith("sink")}
        require(len(targets) == 129, "sorties")
        p0 = {**self.opening["p"], **dict.fromkeys(day.idle, 5e6)}
        previous = opening = module.inventory(self.opening["pipes"], day.volumes, p0,
                                              self.opening["q"], day.arcs)
        rates, rows, changes = {k: [] for k in targets}, [], []
        digest = sha256()
        order, state, position = command(plan, demand), prior.regime(self.opening), None
        start = START
        with path.open("rb") as stream:
            header = json.loads(next(stream))
            check_header(header, plan, demand, self.point, self.archive)
            require(header["pipes"] == self.opening["pipes"], "état de 6 h non contrôlé")
            for t in clock(demand):
                raw = next(stream)
                digest.update(raw)
                row = json.loads(raw)
                module.DT = START + t - start
                previous, metrics = prior.step(day, plan, row, previous, START + t, None,
                                               targets, rates, order)
                rows.append(dict(metrics, dt=module.DT))
                current, position = prior.regime(row), prior.mode(day, row)
                if current != state:
                    require([k for k in state if state[k] != current[k]] == [prior.SWITCH], "bascule imprévue")
                    changes.append(dict(end_s=START + t - CUT, mode=position))
                state, start = current, START + t
            end = json.loads(next(stream))
            require(not stream.read(1) and end["event"] == "complete" and end["steps"] == len(rows)
                    and not end["reductions"], "fin de calcul")
        delta = prior.prior.difference(self.opening["pipes"], row["pipes"], self.volumes)
        full_day = controle50.CUT
        controle50.CUT = SPAN  # account exige la durée exacte de la période
        try:
            result = prior.account(rows, rates, fsum(opening.values()),
                                   self.opening["cumulative_error_kg"], delta, targets, False)
        finally:
            controle50.CUT = full_day
        critical = c12.critical_nomination(rows)
        nominal = fsum(self.nominal_stock.values())
        if result["closing_kg"] < nominal - MASS_KG:
            result["failures"].append("stock final sous le stock nominal")
        result.update(closing_minus_nominal_kg=result["closing_kg"] - nominal,
                      premium_supply_kg=fsum(r["dt"]*r["supply_kg_s"] for r in rows if r["t"] <= START + 10800),
                      rejected=end["rejected"], changes=changes, samples_sha256=digest.hexdigest(),
                      margin_pa=critical["margin_pa"], margin_node=critical["node"])
        return result, rates


def cost(run, premium):
    return PRICE*(run["supply_kg"] - run["change_kg"]) + premium*run["premium_supply_kg"]


def floor(premium):
    return 2*MASS_KG*(PRICE + premium + HALF_WIDTH)


def pick(scores, limit):
    """Le plus petit score, ou rien si le suivant est dans le plancher de calcul."""
    ranked = sorted(scores, key=scores.get)
    if len(ranked) > 1 and scores[ranked[1]] - scores[ranked[0]] <= limit:
        return None
    return ranked[0]


def rank(runs):
    answers = []
    for premium in PREMIUMS:
        band = [max(0., premium - HALF_WIDTH), premium + HALF_WIDTH]
        costs = {k: cost(r, premium) for k, r in runs.items()}
        worst = {k: max(cost(r, x) - min(cost(o, x) for o in runs.values()) for x in band)
                 for k, r in runs.items()}
        best = min(costs.values())
        answers.append(dict(premium_eur_kg=premium, floor_eur=floor(premium),
                            nominal=pick(costs, floor(premium)), minimax=pick(worst, floor(premium)),
                            extra_cost_eur={k: v - best for k, v in costs.items()},
                            worst_regret_eur=worst))
    return answers


def admissible(runs):
    """Écarter un programme refusé, ou dont le stock final diffère de celui du premier retenu."""
    kept, stock = {}, None
    for plan, run in runs.items():
        if run["failures"]:
            continue
        stock = run["closing_kg"] if stock is None else stock
        if abs(run["closing_kg"] - stock) > STOCK_RELATIVE*stock:
            run["failures"].append("stock final différent")
            continue
        kept[plan] = run
    return kept


def compare(folder, demand, bench):
    replays = {plan: bench.replay(folder / f"{plan}.jsonl", plan, demand) for plan in HOURS}
    runs = {k: r for k, (r, _) in replays.items()}
    reference = replays["garder"][1]
    for _, rates in replays.values():
        for node, values in reference.items():
            require(max(abs(a-b) for a, b in zip(values, rates[node], strict=True))
                    <= ref.SPEC["service_step_limit_kg_s"], "service différent")
    kept = admissible(runs)
    return dict(demand=demand, grid_s=GRIDS[demand][0], runs=runs, admissible=[*kept],
                rankings=rank(kept) if len(kept) > 1 else None)


def judge(choice, actual):
    answers = []
    for before, after in zip(choice["rankings"], actual["rankings"], strict=True):
        extra = after["extra_cost_eur"]
        picks = {rule: before[rule] for rule in ("nominal", "minimax")}
        regrets = {rule: None if k is None else extra[k] for rule, k in picks.items()}
        answers.append(dict(premium_eur_kg=before["premium_eur_kg"], choice=picks, regret_eur=regrets,
                            midnight_plan_regret_eur=extra.get("garder"),
                            confirmed={rule: r is not None and r <= after["floor_eur"]
                                       for rule, r in regrets.items()}))
    return answers


def resumed(continuous, resumed_path):
    """La suite reprise à 6 h redonne les mêmes octets que le calcul continu."""
    def samples(path):
        with path.open("rb") as stream:
            return [line for line in stream if b'"event":"sample"' in line]
    old, new = samples(continuous), samples(resumed_path)
    return dict(steps=len(new), identical=bool(new) and old[-len(new):] == new)


if __name__ == "__main__":
    mode, folder, *paths = sys.argv[1:]
    folder = Path(folder)
    with localcontext() as ctx:
        ctx.prec = 75
        bench = Bench(Path(paths[0]), folder / "continu.jsonl", folder / "h30.json", *map(Path, paths[1:3]))
        if mode == "choisir":
            result = compare(folder / "prev", "annoncee", bench)
        else:
            raw = (folder / "choix.json").read_bytes()
            choice = json.loads(raw)
            actual = compare(folder / "real", "realisee", bench)
            result = dict(resume=resumed(folder / "continu.jsonl", folder / "original.jsonl"),
                          choice_sha256=sha256(raw).hexdigest(), forecast=choice, actual=actual,
                          verdict=judge(choice, actual) if choice["rankings"] and actual["rankings"] else None)
    print(json.dumps(result, indent=1, ensure_ascii=False, allow_nan=False))
