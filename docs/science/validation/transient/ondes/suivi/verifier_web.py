"""Audit six downloaded single-pipe studies using the original numerical limits."""
from hashlib import sha256
import json
from pathlib import Path
import sys

from mesurer import bench, screen, experiment
from transport import Step


def check_browser(folder, log):
    names = {f"{cells}-{tag}.json" for cells, _ in bench.C["grids"]
             for tag in ("open", "close")} | {"session.json"}
    seen = set()
    for line in log.read_text().splitlines():
        if line.startswith("PIPE "):
            item = json.loads(line[5:])
            name = item["name"]
            bench.need(name in names and name not in seen, "unexpected artifact")
            seen.add(name)
            bench.need(sha256((folder/name).read_bytes()).hexdigest() == item["sha256"], name)
    bench.need(seen == names, "incomplete run")
    session = bench.load(folder/"session.json")
    bench.need(session["contract"] == bench.SHA and not session["errors"], "browser session")

    def read_case(c, cells, dt, threshold):
        close = threshold == c["close_below_pa"]
        tag = "close" if close else "open"
        bundle = bench.load(folder/f"{cells}-{tag}.json")
        request, response = bundle["request"], bundle["result"]
        bench.need(bundle["schema_version"] == "gazflow-characteristic-pipe/v1" and
                   abs(bundle["minimum_outlet_pa_abs"] - c["minimum_pa"]) < 1e-6, "limit")
        bench.need(request["cells"] == cells and request["friction"] is True and
                   request["max_step_s"] == dt and request["duration_s"] == c["horizon_s"]
                   and request["profile_times_s"] == [4, 8], "study settings")
        bench.need(request["closure"]["kind"] == "below" and
                   abs(request["closure"]["outlet_pa"]-threshold) < 1e-6, "threshold")
        pipe = request["pipe"]
        bench.need(all(pipe[k] == c[k] for k in experiment.CONFIG), "geometry and gas")
        for (t,p),(u,q) in zip(pipe["source_pa"], c["source_pa"], strict=True):
            bench.need(t == u and abs(p-q) < 1e-6, "source")
        bench.need(response["method"] == "isolated_characteristic_pipe/v1" and
                   abs(response["initial_mass_kg"]-bench.M0) <= 1e-11*bench.M0, "inventory")
        bench.need([profile["time_s"] for profile in response["profiles"]] == [4, 8], "profiles")
        for profile in response["profiles"]:
            rows = profile["relative_pressure_pa_and_flow_kg_s"]
            bench.need(len(rows) == cells and all(len(row) == 2 for row in rows), "profile size")
            for p,q in rows:
                bench.number(p)
                bench.number(q)
        return response["action_s"], [Step(**sample) for sample in response["samples"]]

    result = screen(solver=read_case)
    result["scope"] = "Six études web de conduite isolée. Calcul distinct du réseau TR-BDF2."
    result["browser"] = session["browser"]
    return result


if __name__ == "__main__":
    print(json.dumps(check_browser(Path(sys.argv[1]), Path(sys.argv[2])),
                     indent=2, allow_nan=False, ensure_ascii=False))
