"""Locate local methane screening results along an oriented GazFlow network."""
import argparse
from datetime import datetime
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import equilibrium as eq


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def parse(raw):
    def invalid(value):
        raise ValueError(f"invalid constant {value}")
    return json.loads(raw.decode("utf-8"), object_pairs_hook=eq.unique_fields, parse_constant=invalid)


def label(name, size):
    require(isinstance(name, str) and name == name.strip() and name
            and name.isprintable() and len(name.encode("utf-16-le")) <= 2 * size, "invalid label")
    return name


def positive(value):
    return eq.number(value) and 0 < float(value) <= 2**53


def topology(network):
    require(isinstance(network, dict) and isinstance(network.get("edges"), list)
            and "elements" not in network and isinstance(network.get("nodes"), list),
            "expected nodes and edges")
    nodes = set()
    for node in network["nodes"]:
        require(isinstance(node, dict), "invalid node")
        key = label(node.get("id"), 80)
        require(key not in nodes, "duplicate node")
        nodes.add(key)
    lengths = {}
    seen = set()
    for edge in network["edges"]:
        require(isinstance(edge, dict), "invalid edge")
        key = label(edge.get("id"), 80)
        require(key not in seen and edge.get("from") in nodes and edge.get("to") in nodes
                and edge["from"] != edge["to"], "invalid endpoints or duplicate edge")
        seen.add(key)
        require(edge.get("kind") in ("pipe", "short_pipe", "valve", "check_valve", "resistor",
                                     "regulator", "cv_valve", "compressor_station"), "unknown edge kind")
        if edge["kind"] == "pipe":
            require(positive(edge.get("length_m")), "invalid pipe length")
            lengths[key] = edge["length_m"]
    require(0 < len(lengths) <= 1000, "expected 1 to 1000 pipes")
    return lengths


def segment(start, end, state, model):
    if state is None:
        p = t = None
        verdict = dict(free_water="indeterminate", hydrate="indeterminate", reason="missing_state")
    else:
        require(isinstance(state, dict), "invalid state")
        p, t = state.get("pressure_pa_abs"), state.get("temperature_k")
        require(positive(p) and positive(t), "invalid pressure or temperature")
        verdict = eq.diagnose(state, model)
    return dict(from_m=start, to_m=end, pressure_pa_abs=p, temperature_k=t,
                free_water=verdict["free_water"], hydrate=verdict["hydrate"], reason=verdict.get("reason"))


def profile(network_raw, observations_raw, model):
    require(model is not None, "missing reference")
    obs = parse(observations_raw)
    require(isinstance(obs, dict) and set(obs) == {"schema_version", "study", "time_utc",
            "network_sha256", "pipes"} and obs["schema_version"] == "gazflow-hydrates-input/v1",
            "unknown profile input")
    require(obs["network_sha256"] == sha256(network_raw).hexdigest(), "wrong network")
    lengths = topology(parse(network_raw))
    study = label(obs["study"], 120)
    instant = obs["time_utc"]
    require(isinstance(instant, str) and re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z", instant),
            "expected UTC timestamp with whole seconds")
    datetime.strptime(instant, "%Y-%m-%dT%H:%M:%SZ")
    states = obs["pipes"]
    require(isinstance(states, dict) and states.keys() <= lengths.keys(), "unknown pipe")
    pipes = []
    count = 0
    for name, length in lengths.items():
        rows = states.get(name, [{"to_m": length, "state": None}])
        require(isinstance(rows, list) and rows, "empty pipe profile")
        count += len(rows)
        require(count <= 1000, "too many segments")
        start = 0
        segments = []
        for row in rows:
            require(isinstance(row, dict) and set(row) == {"to_m", "state"}, "invalid segment")
            end = row["to_m"]
            require(positive(end) and float(start) < float(end) <= float(length),
                    "positions must increase along the pipe")
            segments.append(segment(start, end, row["state"], model))
            start = end
        require(start == length, "incomplete pipe profile")
        pipes.append(dict(id=name, length_m=length, segments=segments))
    return dict(schema_version="gazflow-hydrates-profile/v1", study=study, time_utc=instant,
                input_sha256=sha256(observations_raw).hexdigest(), model="gazflow-e08-srd156-v1", pipes=pipes)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("network", type=Path)
    parser.add_argument("observations", type=Path)
    parser.add_argument("--cache", type=Path, default=eq.CACHE)
    args = parser.parse_args()
    try:
        model, _ = eq.load(args.cache)
        out = profile(args.network.read_bytes(), args.observations.read_bytes(), model)
        print(json.dumps(out, ensure_ascii=False, indent=2, allow_nan=False))
    except (OSError, ValueError, TypeError, RecursionError, OverflowError) as error:
        print(f"Profil refusé. {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
