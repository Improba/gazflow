"""Static cuts from the original network and active pressure dependencies from SI fields."""
from collections import defaultdict
import math


def require(ok, label):
    if not ok:
        raise ValueError(f"floating pressure proof: {label}")


def kind(e):
    return e.tag.split("}")[-1]


def components(nodes, links, keep):
    graph = defaultdict(list)
    for k,e in links.items():
        if keep(k, e):
            a,b = e.attrib["from"],e.attrib["to"]
            graph[a].append(b)
            graph[b].append(a)
    unseen = set(nodes)
    while unseen:
        todo = [unseen.pop()]
        group = set(todo)
        while todo:
            for k in graph[todo.pop()]:
                if k in unseen:
                    todo.append(k)
                    group.add(k)
                    unseen.remove(k)
        yield group


def service(e):
    return kind(e) == "controlValve" and e.get("internalBypassRequired") == "0"


def candidates(nodes, links, nominal):
    # A stopped station in this all-open case has an existing lossless path between
    # its ports. Joining them therefore leaves the component partition unchanged.
    groups = list(components(nodes, links, lambda k,e: not service(e)))
    require(len(groups) == 39, "passive partition")
    zones = {}
    for group in groups:
        if "source_11" in group or any(nominal.get(k, 0) != 0 for k in group):
            continue
        border, inside = {}, set()
        for k,e in links.items():
            a,b = e.attrib["from"] in group,e.attrib["to"] in group
            if a and b:
                inside.add(k)
            elif a != b:
                require(service(e), k)
                border[k] = "out" if a else "in"
        require(border and len(inside) == len(group)-1, "expected tree")
        require(group.isdisjoint({"source_11","innode_3203","innode_3202","innode_2802",
                                  "innode_1220","sink_926"}) and "controlValve_116" not in border,
                "reference or study branch in floating zone")
        zones[min(group)] = (group,border,inside)
    require(len(zones) == 8 and sum(len(g) for g,_,_ in zones.values()) == 36
            and sum(len(b) for _,b,_ in zones.values()) == 13
            and sum(len(set(b.values())) == 1 for _,b,_ in zones.values()) == 6,
            "unexpected cut census")
    return zones


def reference_scale(nodes, links, inj):
    # The pressure reference is source_11. Only fixed mass injections set the flow scale.
    def contracted(k,e):
        if kind(e) in ("shortPipe","valve"):
            return True
        if kind(e) == "controlValve":
            return not service(e)
        if kind(e) == "resistor":
            return any(kind(v) in ("pressureLoss","dragFactor") and float(v.get("value")) == 0
                       for v in e)
        return False

    position = {k:i for i,k in enumerate(nodes)}
    groups = components(nodes,links,contracted)
    rates = (sum(inj[k] for k in sorted(g,key=position.get) if k != "source_11") for g in groups)
    return max(1.,max(map(abs,rates)))


def terminal_losses(e):
    require(e.find("{*}pressureSet") is None and e.find("{*}dragFactorIn") is None
            and e.find("{*}dragFactorOut") is None, "control or drag at island boundary")
    terms = [e.find("{*}pressureLoss" + side) for side in ("In","Out")]
    require(all(v is not None and v.get("unit") == "bar" for v in terms), "terminal loss unit")
    return sum(float(v.attrib["value"])*1e5 for v in terms)


def verify_islands(nodes, links, nominal, p, flow, inj, modes, gauges, continuity, *, targets=None):
    zones = candidates(nodes,links,nominal)
    scale = reference_scale(nodes,links,inj)
    tol = continuity*scale
    expected = set()
    observations = []
    for name,(group,border,inside) in sorted(zones.items()):
        require(all(inj[k] == 0 for k in group), f"nonzero injection in {name}")
        transit = any(abs(flow[k]) > tol for k in border)
        if transit:
            require(len(set(border.values())) == 2 and all(flow[k] > tol for k in border),
                    f"one-sided transfer in {name}")
        else:
            require(all(abs(flow[k]) <= tol for k in inside), f"internal transfer in {name}")
        cut = {}
        for k,direction in sorted(border.items()):
            e = links[k]
            mode = modes[k]
            require(mode["element"] == "regulator", k)
            gap = p[e.get("to")] - (p[e.get("from")] - terminal_losses(e))
            if transit and targets is not None and k in targets:
                # A pressure-controlled outlet can supply a terminal sector from a formerly
                # floating island. The caller still rejects every change of the gauge set.
                require(abs(p[e.get("to")] - targets[k]) <= 1 and gap < 0
                        and mode["mode"] == {"pressure": "regulating"}, k)
            elif transit:
                require(abs(gap) <= 1 and mode["mode"] in (
                    {"pressure":"wide_open"}, "outside_technical_limits"), k)
            else:
                require(gap >= -1 and mode["mode"] in (
                    "automatic_closed", {"closing_boundary":"wide_open"}), k)
                if mode["mode"] == "automatic_closed":
                    require(gap > 0, k)
                else:
                    require(abs(gap) <= 1, k)
            # At the lower projection bound itself the pressure relation is still active.
            detached = flow[k]/scale - gap/10101325 < 0
            cut[k] = dict(direction=direction, mode=mode["mode"], flow_kg_s=flow[k],
                          closed_margin_pa=gap, detached=detached)
        floating = not transit and all(item["detached"] for item in cut.values())
        if floating:
            expected.add(name)
        observations.append(dict(representative=name, nodes=sorted(group), cut=cut,
            internal_peak_kg_s=max((abs(flow[k]) for k in inside), default=0.),
            no_transfer_kg_s=tol, transit=transit, floating=floating, gauge_pa=gauges.get(name),
            representative_pa=p[name]))
    require(expected == gauges.keys(), f"expected {sorted(expected)}, read {sorted(gauges)}")
    for k,v in gauges.items():
        require(type(v) in (float,int) and math.isfinite(v) and v > 0 and abs(p[k]-v) <= 1, k)
    return observations
