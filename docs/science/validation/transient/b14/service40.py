"""Vérifie le service massique de GasLib-40 aux instants effectivement publiés."""
from math import fsum, isfinite
import re


TIMES = tuple(range(300, 86_401, 300))
SINK_COUNT = 29
TOLERANCE = 1e-6


def require(ok, message):
    if not ok:
        raise ValueError(message)


def finite(value):
    return type(value) in (float, int) and isfinite(value)


def bind_exports(records, rows):
    """Les empreintes des exports détaillés viennent du même journal que les ZIP."""
    seen = set()
    for record in records:
        variant = record.get("variant")
        key = record.get("export_sha256")
        require(record.get("network") == "GasLib-40" and variant in rows
                and "export_sha256" not in rows[variant]
                and isinstance(key, str) and re.fullmatch(r"[a-f0-9]{64}", key) and key not in seen,
                "Identité F1-EXPORT étrangère, invalide ou dupliquée")
        expected = rows[variant]["browser"]
        require(record.get("run") == expected["run"] and record.get("zip_sha256") == expected["zip_sha256"],
                "Export détaillé et ZIP issus de calculs différents")
        rows[variant]["export_sha256"] = key
        seen.add(key)


def topology(network, prescribed):
    nodes = {node["id"]: node for node in network["nodes"]}
    require(len(nodes) == len(network["nodes"]) and set(prescribed) == {n for n in nodes if nodes[n]["kind"] == "exit"}
            and len(prescribed) == SINK_COUNT, "Les 29 sorties prescrites doivent correspondre à la topologie du ZIP")
    ports = {node: [] for node in prescribed}
    fuel_sources = {}
    edges = set()
    for edge in network["edges"]:
        origin, dest, link = edge["from"], edge["to"], edge["id"]
        require(link not in edges and origin in nodes and dest in nodes, "Extrémité inconnue ou ouvrage dupliqué")
        edges.add(link)
        if origin in ports:
            ports[origin].append(("inlet_mass_flow_kg_s", link, -1))
        if dest in ports:
            ports[dest].append(("outlet_mass_flow_kg_s", link, 1))
        fuel = edge.get("fuel_gas_node")
        if edge["kind"] == "compressor_station" and fuel is not None and fuel != origin:
            require(fuel in nodes, "Nœud de prélèvement du combustible absent")
            if fuel in ports:
                fuel_sources[link] = fuel
    require(all(ports.values()), "Sortie prescrite sans ouvrage raccordé")
    return ports, fuel_sources


def commanded(profile, time):
    points = profile["points"]
    hour = int(time) // 3600
    if hour == 24:
        return -points[-1]["value"]
    fraction = (time - hour * 3600) / 3600
    return -(points[hour]["value"] * (1 - fraction) + points[hour + 1]["value"] * fraction)


def observed(step, ports, fuel_sources):
    fuel = {node: [] for node in ports}
    for station, node in fuel_sources.items():
        report = step.get("compressor_stations", {}).get(station, {})
        actual = report.get("fuel_node_id")
        rate = report.get("fuel_kg_s")
        # A local aspiration withdrawal is already represented by the two port flows.
        if ("fuel_node_id" not in report or not finite(rate) or rate < 0
                or actual not in (None, node) or (rate > 0 and actual != node)):
            fuel[node].append(None)
        elif actual == node:
            fuel[node].append(-rate)
    for node, endpoints in ports.items():
        values = [(step.get(field, {}).get(link), sign) for field, link, sign in endpoints]
        if all(finite(value) for value, _ in values) and all(finite(value) for value in fuel[node]):
            yield node, fsum(value * sign for value, sign in values) + fsum(fuel[node])


def verify_service(export, network, study, browser, archive_times):
    require(export.get("schema_version") == "gazflow-export/v2" and export.get("kind") == "transient",
            "L’export détaillé n’est pas un transitoire v2")
    result = export["result"]
    require(result["run_id"] == browser["run"]
            and result["model_stamp"]["network_sha256"] == study["network_sha256"] == browser["network_sha256"]
            and result["status"] == browser["status"] and result["accepted_step_count"] == browser["steps"]
            and result["last_accepted_time_s"] == browser["time_s"],
            "Export détaillé différent de l’exécution archivée")
    require(result["units"]["mass_flow"] == "kg/s", "Les débits de l’export ne sont pas déclarés en kg/s")
    steps = result["accepted_steps"]
    times = [step["time_s"] for step in steps]
    require(times == archive_times and len(times) == browser["steps"] and all(time in TIMES for time in times),
            "Les instants de l’export ne correspondent pas aux pas publiés du ZIP")
    prescribed = study["boundary_profiles"]["mass_injection_kg_s"]
    require(not set(prescribed) & set(study["conditions"].get("pressure_pa_abs", {})),
            "Une sortie prescrite est aussi déclarée à pression imposée")
    ports, fuel_sources = topology(network, prescribed)
    worst = None
    covered = 0
    complete_instants = 0
    for step, time in zip(steps, times, strict=True):
        samples = list(observed(step, ports, fuel_sources))
        complete_instants += len(samples) == SINK_COUNT
        covered += len(samples)
        for node, value in samples:
            error = abs(value - commanded(prescribed[node], time))
            if worst is None or error > worst[0]:
                worst = (error, node, time)
    return {"covered": covered, "complete_instants": complete_instants, "worst": worst}
