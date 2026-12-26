"""Choisir la suite du programme à 6 h, puis comparer ce choix aux réalisations."""
from copy import deepcopy
from decimal import localcontext
from hashlib import sha256
from itertools import combinations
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
MASS_KG = 1e-4  # plancher de calcul du classement (bilan), inchangé
# Prix de référence du gaz pour l'enjeu de clôture : le plus élevé des prix de valorisation
# du barème de decision38 (achat et stock terminal, 0,50 €/kg), celui du coût de cette fiche.
TARIFF = json.loads((HERE.parent / "decision38" / "hypothese.json").read_text())
REFERENCE_PRICE = max(TARIFF["purchase_eur_kg"], TARIFF["terminal_eur_kg"])
require(PRICE == REFERENCE_PRICE, "prix de référence du gaz")

# Clôture du stock (amendement du 25 décembre 2026, voir critere.txt).
# Le critère porte sur S0, le stock ramené à la température de référence aux pressions
# finales : la somme par maille du stock S, avec la masse volumique isotherme
# rho(p, T_ref) que le calcul écrit à chaque point de conduite (« reference_pipes »).
# Sa tolérance se déduit de la résolution en pression garantie par Newton
# (back/crates/gazflow-core/src/steady/newton.rs, `converged` et `step_norm`) :
# la dernière correction de chaque inconnue de pression mise à l'échelle par
# pressure_ref vérifie |dp| / max(|p| / p_ref, 1) <= relative_tolerance * p_ref,
# soit |dp| <= relative_tolerance * p_ref puisque p <= p_ref ici. p_ref est la plus
# grande pression imposée (assembly/system/prepare.rs) : l'ancre source_28 à 83,9 bar.
# Tolérance face au nominal = dS0/dp * (résolution du transitoire + du stationnaire), avec
# dS0/dp = somme V (drho/dp_a + drho/dp_b) / 2 au même état, écrite par le calcul. Le terme
# stationnaire (relative_tolerance 1e-8) domine : c'est une borne lâche.
P_REF = 8390000.
ANCHOR = "source_28"
LAWS = ("thermal_relaxation", "isothermal")
LATER_KEYS = (("model_options", "pipe_storage"), ("solver_options", "composition_coupling"))


def storage_law(stamp):
    """Loi de stockage d'une estampille ; absente, c'est un calcul isotherme antérieur."""
    law = stamp["model_options"].get("pipe_storage", "isothermal")
    require(law in LAWS, "loi de stockage")
    return law


def without_later_keys(stamp):
    """Estampille comparable à celle du stationnaire archivé, antérieur aux deux clés."""
    stamp = deepcopy(stamp)
    for group, key in LATER_KEYS:
        stamp[group].pop(key, None)
    return stamp


def resolution_pa(stamp):
    return stamp["solver_options"]["relative_tolerance"] * P_REF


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


def check_header(header, plan, demand, point, archive, law):
    raw = json.loads(archive)
    require(header["event"] == "initial" and header["trial"] == plan and header["demand"] == demand
            and header["offset_s"] == START == raw["at_s"], "programme ou départ")
    require(header["archive_sha256"] == sha256(archive).hexdigest()
            and header["pipes"] == raw["state"]["pipes"], "archive de 6 h")
    require(storage_law(header["stamp"]) == law, "loi de stockage différente de celle du jour 1")
    require(bool(raw["state"].get("pipe_cell_temperature_offset_k"))
            == (law == "thermal_relaxation"), "écarts de température de l'état de 6 h")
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
        anchor = self.point["verified"]["boundaries"][ANCHOR]
        require(anchor["pressure_anchor"] and anchor["pressure_pa_abs"] == P_REF, "pression de référence")
        self.data, self.archive = data, archive.read_bytes()
        with day1.open() as stream:
            self.day1 = json.loads(next(stream))
        # La loi et le couplage sont vérifiés ici, puis retirés pour la comparaison
        # historique avec l'estampille du stationnaire, qui ne les porte pas.
        stamp = self.day1["stamp"]
        self.law = storage_law(stamp)
        self.coupling = stamp["solver_options"].get("composition_coupling", "lagged")
        require(self.coupling in ("lagged", "predicted"), "couplage de composition")
        self.day1["stamp"] = without_later_keys(stamp)
        self.steady_resolution_pa = resolution_pa(self.point["stamp"])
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

    def reference_stock(self, day, module, row):
        """S0 et dS0/dp, par la formule du stock S, à partir des valeurs écrites par le calcul.

        Sans ces valeurs (journaux antérieurs au 25 décembre 2026), seul un calcul isotherme
        est admis : la masse volumique stockée y est rho(p, T_ref), donc S0 = S, et la pente
        reste inconnue (tolérance nulle : égalité exacte exigée)."""
        p = {**row["p"], **dict.fromkeys(day.idle, 5e6)}
        stored = fsum(module.inventory(row["pipes"], day.volumes, p, row["q"], day.arcs).values())
        references = row.get("reference_pipes")
        if references is None:
            require(self.law == "isothermal", "masses volumiques de référence absentes")
            return stored, stored, None
        require(references.keys() == row["pipes"].keys(), "conduites de référence")
        points = {k: [dict(point, density_kg_m3=r[0]) for point, r in
                      zip(row["pipes"][k], references[k], strict=True)] for k in row["pipes"]}
        if self.law == "isothermal":
            require(points == row["pipes"], "rho(p, T_ref) différente du stockage isotherme")
        s0 = fsum(module.inventory(points, day.volumes, p, row["q"], day.arcs).values())
        slope = fsum(day.volumes[k] * (a[1] + b[1]) / 2 for k, (a, b) in references.items())
        return stored, s0, slope

    def pressure_gap(self, day, row):
        """Écart des pressions finales aux pressions nominales, pondéré par V drho/dp."""
        references = row.get("reference_pipes")
        if references is None:
            return None
        weighted = fsum(day.volumes[k] * fsum(r[1] * (point["pressure_pa_abs"] - first["pressure_pa_abs"])
                                              for point, first, r in zip(row["pipes"][k], self.day1["pipes"][k],
                                                                         references[k], strict=True)) / 2
                        for k in references)
        gaps = [point["pressure_pa_abs"] - first["pressure_pa_abs"]
                for k in references for point, first in zip(row["pipes"][k], self.day1["pipes"][k])]
        return dict(linearized_kg=weighted, largest_pa=max(gaps, key=abs),
                    mean_pa=weighted / fsum(day.volumes[k] * (a[1] + b[1]) / 2
                                            for k, (a, b) in references.items()))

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
            check_header(header, plan, demand, self.point, self.archive, self.law)
            resolution = resolution_pa(header["stamp"])
            require(header["stamp"]["solver_options"].get("composition_coupling", "lagged") == self.coupling,
                    "couplage différent de celui du jour 1")
            require(header["pipes"] == self.opening["pipes"], "état de 6 h non contrôlé")
            last = row = None
            for t in clock(demand):
                raw = next(stream)
                digest.update(raw)
                last, row = row, json.loads(raw)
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
        stored, s0, slope = self.reference_stock(day, module, row)
        require(stored == result["closing_kg"], "stock final")
        before = self.reference_stock(day, module, last)
        # Résolution : état final (ce calcul) et état nominal (stationnaire archivé).
        tolerance = 0. if slope is None else slope * (resolution + self.steady_resolution_pa)
        if s0 < nominal - tolerance:
            result["failures"].append("stock final sous le stock nominal")
        dt = rows[-1]["dt"]
        result.update(pipe_storage=self.law,
                      closing_reference_kg=s0, closing_thermal_kg=stored - s0,
                      closing_minus_nominal_kg=stored - nominal,
                      reference_minus_nominal_kg=s0 - nominal,
                      reference_slope_kg_pa=slope, pressure_resolution_pa=resolution,
                      nominal_pressure_resolution_pa=self.steady_resolution_pa,
                      nominal_tolerance_kg=tolerance,
                      pressure_gap=self.pressure_gap(day, row),
                      final_rates_kg_s=dict(stock=(stored - before[0]) / dt,
                                            reference=(s0 - before[1]) / dt),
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


def closure(runs):
    """Écarts de clôture entre programmes admis, sur toutes les paires, sans programme de référence.

    L'enjeu de clôture E valorise le plus grand écart de stock réel S au prix de référence du gaz.
    L'écart de S0 est publié pour information ; il ne bloque pas."""
    pairs = [*combinations(runs.values(), 2)]
    stock = max(abs(a["closing_kg"] - b["closing_kg"]) for a, b in pairs)
    return dict(max_stock_gap_kg=stock, stake_eur=REFERENCE_PRICE * stock,
                max_reference_gap_kg=max(abs(a["closing_reference_kg"] - b["closing_reference_kg"])
                                         for a, b in pairs))


def margin(costs):
    """Plus petit écart de coût entre deux programmes consécutifs du classement."""
    ordered = sorted(costs.values())
    return min(b - a for a, b in zip(ordered, ordered[1:]))


def rank(runs):
    """Classement par tarif, déclaré seulement si l'enjeu de clôture E reste sous la marge M.

    Là où le tarif valorise déjà la variation de stock, E ne sert que de garde : aucun coût
    n'est corrigé. Au tarif sans majoration comme aux autres, E < M est la seule condition."""
    stake = closure(runs)["stake_eur"]
    answers = []
    for premium in PREMIUMS:
        band = [max(0., premium - HALF_WIDTH), premium + HALF_WIDTH]
        costs = {k: cost(r, premium) for k, r in runs.items()}
        worst = {k: max(cost(r, x) - min(cost(o, x) for o in runs.values()) for x in band)
                 for k, r in runs.items()}
        best = min(costs.values())
        gap = margin(costs)
        decided = stake < gap
        answers.append(dict(premium_eur_kg=premium, floor_eur=floor(premium),
                            closure_stake_eur=stake, decision_margin_eur=gap,
                            stake_to_margin=stake / gap if gap > 0 else None, decided=decided,
                            nominal=pick(costs, floor(premium)) if decided else None,
                            minimax=pick(worst, floor(premium)) if decided else None,
                            extra_cost_eur={k: v - best for k, v in costs.items()},
                            worst_regret_eur=worst))
    return answers


def admissible(runs):
    """Programmes sans échec. Le stock final n'est plus comparé d'un programme à l'autre :
    son écart est une grandeur physique, jugée par l'enjeu de clôture du classement."""
    return {plan: run for plan, run in runs.items() if not run["failures"]}


def compare(folder, demand, bench):
    replays = {plan: bench.replay(folder / f"{plan}.jsonl", plan, demand) for plan in HOURS}
    runs = {k: r for k, (r, _) in replays.items()}
    reference = replays["garder"][1]
    for _, rates in replays.values():
        for node, values in reference.items():
            require(max(abs(a-b) for a, b in zip(values, rates[node], strict=True))
                    <= ref.SPEC["service_step_limit_kg_s"], "service différent")
    kept = admissible(runs)
    return dict(demand=demand, grid_s=GRIDS[demand][0], pipe_storage=bench.law,
                composition_coupling=bench.coupling, runs=runs, admissible=[*kept],
                closure=closure(kept) if len(kept) > 1 else None,
                rankings=rank(kept) if len(kept) > 1 else None)


def judge(choice, actual):
    law = choice.get("pipe_storage", "isothermal")
    require(law in LAWS and law == actual.get("pipe_storage", "isothermal"),
            "lois de stockage différentes ou inconnues")
    answers = []
    for before, after in zip(choice["rankings"], actual["rankings"], strict=True):
        require(before["premium_eur_kg"] == after["premium_eur_kg"], "tarifs de comparaison différents")
        extra = after["extra_cost_eur"]
        picks = {rule: before[rule] for rule in ("nominal", "minimax")}
        # A plan admitted in the forecast can fail when replayed with realized demand.
        regrets = {rule: extra.get(k) for rule, k in picks.items()}
        decided = dict(forecast=before.get("decided", True), actual=after.get("decided", True))
        answers.append(dict(premium_eur_kg=before["premium_eur_kg"], choice=picks, regret_eur=regrets,
                            decided=decided,
                            midnight_plan_regret_eur=extra.get("garder"),
                            confirmed={rule: all(decided.values()) and r is not None and r <= after["floor_eur"]
                                       for rule, r in regrets.items()}))
    return answers


def resumed(continuous, resumed_path):
    """Comparer chaque pas depuis 6 h, sur le calendrier du programme d'origine."""
    def read(stream, event):
        raw = stream.readline()
        require(raw, f"{event} absent de {stream.name}")
        row = json.loads(raw)
        require(row["event"] == event, f"{event} attendu dans {stream.name}")
        return raw, row

    def sample(stream, time):
        raw, row = read(stream, "sample")
        require(row["time_s"] == time, f"pas attendu à {time} s dans {stream.name}")
        return raw

    # Le programme d'origine suit la grille de regimes54, avant le report de pointe.
    _, ends = prior.calendar(GRIDS["annoncee"][0])
    count, identical = 0, True
    with continuous.open("rb") as old, resumed_path.open("rb") as new:
        for stream, trial, offset in ((old, "actual_quarter", CUT), (new, "original", START)):
            _, header = read(stream, "initial")
            require(header["trial"] == trial and header["offset_s"] == offset, "départ de reprise")
        for t in ends:
            expected = sample(old, t)
            if t > START:
                count += 1
                if sample(new, t) != expected:
                    identical = False
        for stream, steps in ((old, len(ends)), (new, count)):
            _, end = read(stream, "complete")
            require(end["steps"] == steps and not stream.read(1), "fin de reprise")
    return dict(steps=count, identical=identical)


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
