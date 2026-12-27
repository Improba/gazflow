"""Audit indépendant des journées 1590 en relaxation, tous nœuds inclus."""
import argparse
import json
from pathlib import Path
import sys

from corridor import HISTORY, TRAJECTORIES, bank, choose, require, trajectory
from relecture59 import BASE, check_windows, differences


class Bench:
    def __init__(self, archive, directory):
        self.archive = archive
        self.actions = bank.inputs(archive, directory / "reference/s2/inputs", "1590")
        self.network = bank.prior.load(archive)
        self.bounds = {n: (bank.bar(e, "pressureMin"), bank.bar(e, "pressureMax"))
                       for n, e in self.network[0].items()}
        require(len(self.bounds) == 4197, "réseau incomplet")
        self.schedules = {}

    def audit(self, doc, grid, program, width=0.001, refinement=None):
        day = doc["day"]
        bank.physics(doc, "1590", "thermal_relaxation", grid)
        require("refusal" not in day and day["restart_s"] == 0 and day["sensitivity"] == "source"
                and day["actions"] == program and len(program) == 24, "rejeu incomplet")
        check_windows(day, grid, None)
        require(day["parcel_reduction"] == dict(width=width, limit=8192)
                and day.get("refinement") == refinement, "politique de regroupement")
        if not refinement:
            require(day["origin_sha256"] == HISTORY["origins_by_width"][str(width)], "origine")
        initial = bank.fingerprint([doc[k] for k in ("conditions", "result", "bounds_density_kg_m3",
                                                      "temperature_k", "nominated_reference_kg_s")]
                                   + [day["initial_mass_kg"]])
        require(initial == BASE["initial_sha256"], "départ modifié")
        stationary = bank.prior.stationary(self.archive, self.network, "1590", doc)
        require(stationary["technical_pass"] and stationary["limits_checked"] == 23284, "permanent")
        self.check_schedule(program, day["schedule_sha256"])
        flows = bank.monitor_flows(self.network[1], doc["bounds_density_kg_m3"])
        row, hours = bank.audit_day(day, "1590", "thermal_relaxation", grid, self.bounds,
                                    flows, program, True, parcel_capacity=8192)
        source = doc["conditions"]["pressure_pa_abs"]["source_11"]
        require(all(abs(p["source_11"] - (source + a["delta_pa"])) <= 1e-7
                    for p, a in zip(hours.values(), program, strict=True)), "pression imposée")
        row["balance_kg"] = max(row["recomputed_max_balance_kg"], row["maximum_step_balance_kg"],
                                max(abs(s["cumulative_balance_kg"]) for s in day["steps"]))
        return row, hours

    def check_schedule(self, program, digest):
        delta = program[-1]["delta_pa"]
        require(program == self.actions[:-1] + [dict(self.actions[-1], delta_pa=delta)],
                "commande hors de la dernière heure")
        require(len(digest) == 64 and len(bytes.fromhex(digest)) == 32
                and (digest == bank.MANIFEST["1590"]["schedule"]) == (program == self.actions),
                "calendrier")
        require(self.schedules.setdefault(delta, digest) == digest
                and len(set(self.schedules.values())) == len(self.schedules), "calendriers incohérents")


def gap(a, b):
    hourly = differences(a, b)
    peak = max(hourly, key=lambda x: x["gap_pa"])
    return dict(**peak, under_5_pa=peak["gap_pa"] < 5,
                pairs=sum(len(p) for p in a.values()),
                above_5_pa=sum(abs(p[n] - b[t][n]) >= 5 for t, p in a.items() for n in p))


def campaign(archive, directory, hours):
    bench = Bench(archive, directory)
    settings, seeds = choose(archive, directory, hours)
    selection, prefix = {6: ("choix.json", "front"), 24: ("amont.json", "amont")}[hours]
    require(settings == json.loads((directory / selection).read_bytes()), "sélection")
    runs, fields, gaps = {}, {}, {}
    for grid in (75, 37.5):
        for kind in ("milieu", "fines", "front"):
            name = f"{kind}{grid}"
            stem = f"{prefix}{grid}" if kind == "front" else name
            path = directory / (stem + ".json")
            digest = bank.digest(path)
            doc = json.loads(path.read_bytes())
            if kind != "front":
                require(trajectory(doc["day"]) == TRAJECTORIES[name], name)
            row, fields[name] = bench.audit(doc, grid, bench.actions,
                                            0.0001 if kind == "fines" else 0.001,
                                            settings if kind == "front" else None)
            require(row["gates"]["limits_and_mass"] and row["balance_kg"] <= 1e-7, name)
            runs[name] = dict(sha256=digest, origin=doc["day"]["origin_sha256"],
                              **{k: row[k] for k in ("elapsed_s", "observed_steps", "rejected",
                                 "balance_kg", "stock_change_kg", "peak_rss_kib",
                                 "max_parcels_per_pipe", "peak_total_parcels", "gates")})
        for kind in ("milieu", "front"):
            gaps[kind + str(grid)] = gap(fields[kind + str(grid)], fields[f"fines{grid}"])
    require(runs["front75"]["origin"] == runs["front37.5"]["origin"]
            and runs["front75"]["origin"] not in HISTORY["origins_by_width"].values(), "reprise")
    gaps["time"] = gap(fields["front75"], fields["front37.5"])
    return dict(depth_h=hours, settings=settings, seeds=seeds, runs=runs, gaps=gaps,
                passed=all(gaps[k]["under_5_pa"] for k in ("front75", "front37.5", "time")))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--hours", type=int, choices=[6, 24], default=6)
    args = parser.parse_args()
    result = campaign(args.archive, args.directory, args.hours)
    print(json.dumps(result, indent=2, allow_nan=False))
    sys.exit(0 if result["passed"] else 1)
