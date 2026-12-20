"""Rebuild the five stationary sector restarts and check raw fields independently."""
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import struct
import sys

from group import valve
from islands import components, kind, service, verify_islands
from read import bar, check, corpus, FILES, measure

STAGES = ("r70", "r56-5", "r56-25", "r56-16", "sectors")
COUNTS = ((669, 1967), (656, 1916), (656, 1897), (656, 1897), (646, 1897), (545, 1570))
AREAS = (107, 1221, 1174, 3019, 2848, 1304, 1, 1060)
G_CONTROLS = "d1533a520681eaf3dbd145e8fa710af1799d5f105a52ff8b11d4356d0272a81e"
REGULATING = {"pressure": "regulating"}


def parse(path, label):
    fields = defaultdict(dict)
    begin = end = None
    for line in path.read_bytes().decode().splitlines():
        if not line.startswith("R08-"):
            continue
        tag, payload = line.split(" ", 1)
        item = json.loads(payload)
        check(item["case"] == label and end is None, "case or late data")
        if tag == "R08-BEGIN":
            check(begin is None and item["inputs"] == FILES, "duplicate begin or corpus")
            begin = item
        elif tag == "R08-DATA":
            check(begin is not None, "early data")
            field = fields[item["field"]]
            for key, value in item["data"]:
                check(key not in field, "duplicate observation")
                field[key] = value
        else:
            check(tag == "R08-END" and begin is not None, "unexpected record")
            end = item
    check(end is not None and "refusal" not in end, f"incomplete or refused study {end}")
    return begin, fields, end


def digest(warm):
    values = [warm[k][name] for k in ("p", "flow") for name in sorted(warm[k])]
    values.extend(x for name in sorted(warm["internal"]) for x in warm["internal"][name])
    return sha256(b"".join(struct.pack("<d", x) for x in values)).hexdigest()


def prepare(source, record, stage):
    nodes, links, _ = source
    begin, data, _ = record
    warm = {k: data[k].copy() for k in ("p", "internal", "flow")}
    targets = warm["targets"] = begin["added_targets_pa"].copy()
    groups = {min(g): g for g in components(
        nodes, links, lambda k, e: not service(e) and kind(e) != "compressorStation")}
    changed = set()
    for number in (AREAS if stage == 5 else ((111,) if stage == 1 else (111, 1235))):
        group = groups[f"innode_{number}"]
        pipes = {k for k,e in links.items() if kind(e) == "pipe" and e.get("to") in group}
        ports = {k:e.get("to") for k,e in links.items() if service(e)
                 and e.get("to") in group and e.get("from") not in group}
        check(ports and not changed.intersection(group | pipes), "sector partition")
        changed.update(group | pipes)
        port = max(data["p"][n] for n in ports.values())
        if stage < 5:
            check(len(ports) == 1, "loop entry")
            target = 383825 if number == 111 else (5000000, 2500000, 1600000)[stage-2]
            targets[next(iter(ports))] = float(target)

            def scale(p):
                return target*(p/port)
        else:
            low = max(bar(nodes[n],"pressureMin") for n in group)
            high = min(min(bar(nodes[n],"pressureMax") for n in group),
                       min(bar(links[k],"pressureOutMax") for k in ports))
            if number == 1304:
                low = max(low, bar(links["controlValve_62"],"pressureInMin"))
            check(low < high, "empty common pressure range")
            factor = round((low+high)/2)/port

            def scale(p):
                return factor*p
            targets.update({k:scale(data["p"][n]) for k,n in ports.items()})
        for n in group:
            warm["p"][n] = scale(data["p"][n])
        for k in pipes:
            warm["internal"][k] = [scale(x) for x in data["internal"][k]]
        if stage == 5:
            for k,n in ports.items():
                if k in ("controlValve_10", "controlValve_58"):
                    targets[k] = low
                    warm["p"][n] = data["p"][n]*(low/data["p"][n])
    return warm, changed


def encode(warm):
    return json.dumps(warm, sort_keys=True, allow_nan=False).encode()


def audit(source, record, stage):
    begin, data, end = record
    check(begin["relative"] == 1e-8 and begin["continuity"] == 1e-12
          and begin["max_cell_m"] == 2000, "resolution settings")
    m, outside = measure(record, *source)
    verify_islands(*source, data["p"], data["flow"], data["injection"], data["modes"],
                   end["floating_pa"], begin["continuity"])
    check(all(m[k] for k in ("service", "balance", "active", "local")), "service or balance")
    check((m["node_violations"], m["pipe_violations"]) == COUNTS[stage], "pressure counts")
    check(len(end["floating_pa"]) == 7, "floating references")
    if stage == 5:
        links = source[1]
        for k, target in begin["added_targets_pa"].items():
            e = links[k]
            p1, p2 = (data["p"][e.get(side)] for side in ("from", "to"))
            mode = data["modes"][k]["mode"]
            if k == "controlValve_10":
                check(mode == "automatic_closed" and abs(data["flow"][k]) < 1e-10
                      and p2 > target, "standby inlet")
            else:
                check(mode == REGULATING and data["flow"][k] > 0 and abs(p2-target) < 1
                      and min(valve(e,p1,p2).values()) >= 0, f"outlet or limit at {k}")
    return outside, {k:m[k] for k in ("node_violations", "pipe_violations", "worst_nodal_kg_s",
                                       "max_exit_error_normal_m3_h", "worst_node_pa", "worst_pipe_pa")}


def replay(source, baseline, root, stop=None):
    record = parse(baseline, "G")
    check(record[0]["controls"] == G_CONTROLS, "wrong G controls")
    outside, first = audit(source, record, 0)
    reports = {"G":first}
    for stage, name in enumerate(STAGES, 1):
        warm, changed = prepare(source, record, stage)
        raw = encode(warm)
        folder = root/name
        if name == stop:
            folder.mkdir()
            (folder/"sector.json").write_bytes(raw)
            return
        check((folder/"sector.json").read_bytes() == raw, "seed changed")
        check((folder/"status").read_text().strip() == "0", "test exit status")
        previous, _, old_end = record
        record = parse(folder/"sector.log", "S")
        begin, _, end = record
        check(all(begin[k] == previous[k] for k in ("network", "gas", "device", "target_pa",
                  "previous_controls", "baseline")), "model or baseline changed")
        check(begin["sector_input_sha256"] == sha256(raw).hexdigest()
              and begin["seed_sha256"] == digest(warm)
              and begin["added_targets_pa"] == warm["targets"], "applied seed or setpoints")
        check(end["floating_pa"].keys() == old_end["floating_pa"].keys(), "changed islands")
        current, reports[name] = audit(source, record, stage)
        check(current <= outside and (outside-current) <= changed, "unexpected pressure change")
        if stage == 5:
            check(current == outside-changed, "remaining sector violation")
        outside = current
    return reports


if __name__ == "__main__":
    if len(sys.argv) not in (4,5) or (len(sys.argv)==5 and sys.argv[4] not in STAGES):
        raise SystemExit("sectors.py DAT G_LOG OUTPUT [r70|r56-5|r56-25|r56-16|sectors]")
    result = replay(corpus(Path(sys.argv[1])), Path(sys.argv[2]), Path(sys.argv[3]), *sys.argv[4:])
    if result:
        print(json.dumps(result, indent=2, allow_nan=False))
