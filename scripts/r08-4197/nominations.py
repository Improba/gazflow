"""Screen all published GasLib-4197 v1 nominations against three fixed cuts."""
from collections import Counter
from decimal import Decimal
from hashlib import sha256
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from islands import kind
from read import SCN, check
from structural import audit, load

FOLDER = Path(SCN).parent
MANIFEST = "8f775c6815c628fd0cede884dff7e179f3f46e89bc3da6656fd1c18738b64f6a"
GAS = "{http://gaslib.zib.de/Gas}"
BYPASSES = ("controlValve_28", "controlValve_110")
GATE = "valve_375"


def withdrawals(raw, expected):
    """Signed normal m³/h, positive for delivery, including inverted nominations."""
    scenario, = ET.fromstring(raw).findall(GAS + "scenario")
    result = {}
    for node in scenario.findall(GAS + "node"):
        key = node.attrib["id"]
        check(key not in result and node.attrib["type"] == expected[key], "service type or duplicate")
        flow, = node.findall(GAS + "flow")
        check(flow.get("unit") == "1000m_cube_per_hour" and flow.get("bound") == "both",
              "expected fixed normal flow")
        value = Decimal(flow.attrib["value"])
        check(value.is_finite(), "non-finite flow")
        result[key] = value * (1000 if expected[key] == "exit" else -1000)
    check(result.keys() == expected.keys(), "missing service")
    return result


def unopposed_demand(values, services):
    """A positive sum alone is insufficient if any flow supplies the cut."""
    flows = [values[key] for key in services]
    return sum(flows) if all(q >= 0 for q in flows) else None


def screen(dat):
    nodes, links, reference, decisions = load(dat)
    proof = audit(nodes, links, reference, decisions)
    conflicts = proof["strict_bypass_conflicts"]
    check(conflicts.keys() == set(BYPASSES), "unexpected bypass cuts")
    # Keep every entry and exit, including those at zero in the reference case.
    expected = {key: "entry" if kind(nodes[key]) == "source" else "exit" for key in reference}
    areas = {key: conflicts[key]["cut"]["nodes"] for key in BYPASSES}
    areas[GATE] = proof[GATE]["nodes"]
    services = {key: sorted(expected.keys() & set(area)) for key, area in areas.items()}

    counts, bands, minima, not_excluded, zero_178 = Counter(), {}, {}, [], []
    manifest = sha256()
    for path in sorted((dat / FOLDER).glob("*.scn")):
        raw = path.read_bytes()
        manifest.update(f"{sha256(raw).hexdigest()}  {path.name}\n".encode("ascii"))
        try:
            values = withdrawals(raw, expected)
        except (ValueError, KeyError, ET.ParseError, ArithmeticError) as error:
            raise ValueError(f"{path.name}: {error}") from error
        demand = {key: unopposed_demand(values, group) for key, group in services.items()}
        triggered = {key for key, q in demand.items() if q is not None and q > 0}
        if triggered.isdisjoint(BYPASSES):
            not_excluded.append(path.name)
        if values["sink_178"] == 0:
            zero_178.append(path.name)
        band = path.stem.split("_")[1]
        tally = Counter({key: int(key in triggered) for key in areas}, total=1)
        counts.update(tally)
        bands.setdefault(band, Counter()).update(tally)
        for key in triggered:
            candidate = (demand[key], path.name)
            minima[key] = min(candidate, minima.get(key, candidate))

    check(counts["total"] == 2859, "incomplete nomination set")
    check(manifest.hexdigest() == MANIFEST, "nomination manifest")
    return dict(input_sha256=proof["input_sha256"], scn_manifest_sha256=MANIFEST,
                services=services, counts=counts, by_band=bands,
                minimum_positive_normal_m3_h={
                    key: dict(value=str(q.normalize()), nomination=name)
                    for key, (q, name) in sorted(minima.items())},
                zero_sink_178=zero_178, not_excluded_by_bypass_cuts=not_excluded,
                global_physical_feasibility="unassessed")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("nominations.py DAT")
    print(json.dumps(screen(Path(sys.argv[1])), indent=2, allow_nan=False))
