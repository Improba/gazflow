"""Audit des commandes et du routage H₂-SimNet, hors chroniques et cibles."""

import argparse
from decimal import Decimal
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import re
from xml.etree import ElementTree as ET
from zipfile import BadZipFile, ZipFile


ROOT = "H2-SimNet-Dataset/"
ARCHIVE_BYTES = 509_236_976
ARCHIVE_DECLARED_SHA256 = "3886e9457001abe3842d0ca46bb3b744d29ca0c0de50e7a625aa4d5611537c05"
MODELS = ROOT + "MATLAB_SIMSCAPE_Simulation/"
NOMINAL = MODELS + "normality_scenarios/normality_datasets/"
DOC = ROOT + "ReadME.txt"
MODEL_PATHS = {
    "nominal": NOMINAL + "Normal_HNetwork_gest_down.slx",
    "anomalous": MODELS + "anomalous_scenarios/Anomalous_HNetwork_gest_down.slx",
}
MODEL_SEALS = {
    "nominal": "2fcf47dfe91adf54b758b3f2562a727755e4f0ecd8bbc8e6783aaceced14f496",
    "anomalous": "b1c0b93579d104127b163d60a49d7163e5afb4776bafb8ddd4b133777349191c",
}
SCRIPTS = frozenset({
    *(NOMINAL + name for name in ("models_launcher.m", "models_launcher.asv", "save_model_data_down.m",
                                  "save_model_data_center.m", "save_model_data_up.m")),
    *(MODELS + "normality_scenarios/" + name for name in ("save_model_script.m", "save_model_script.asv")),
})
ALLOWED_READS = {DOC, *MODEL_PATHS.values(), *SCRIPTS}
CASES = ("leakG3", "startdelayC1")
CHANNELS = {
    "PS2": ("51", "57", "S2", "2", "pressure_sensor2"),
    "PS7": ("318", "319", "S7", "7", "pressure_sensor7"),
    "MFS4": ("196", "199", "M4", "16", "flow_sensor4"),
}


def need(condition, reason):
    if not condition:
        raise ValueError(reason)


def read_metadata(archive, member):
    need(member in ALLOWED_READS, f"Charge utile exclue de l’audit, {member}")
    return archive.read(member)


def catalogue(infos):
    fields = {info.filename: info for info in infos}
    need(len(fields) == len(infos), "Noms de membres répétés dans l’archive")
    result = {}
    for case in CASES:
        members = {}
        for variant, prefix in (("noisy", ROOT), ("clean", ROOT + "H2-SimNet-clean/")):
            for format_name in ("csv", "parquet"):
                path = f"{prefix}anomalous-scenarios/{format_name}/anom_gestdown/constant_segment/{case}.{format_name}"
                need(path in fields, f"Membre manquant, {path}")
                info = fields[path]
                members[f"{variant}_{format_name}"] = dict(path=path, size_bytes=info.file_size,
                                                            archive_crc32=f"{info.CRC:08x}")
        result[case] = members
    homonyms = sorted(name for name in fields if "/anom_gestdown/start_transient/" in name
                      and PurePosixPath(name).stem in CASES)
    return result, homonyms


def declared_scenarios(text):
    result = {}
    for line in text.splitlines():
        items = [value.strip() for value in line.split("|")]
        if len(items) != 5:
            continue
        component, description, intensity, time, phase = items
        if component == "G3" and description.startswith("Leak"):
            case = "leakG3"
        elif component == "C1" and description == "Compressor Start Delay":
            case = "startdelayC1"
        else:
            continue
        need(case not in result, f"Description répétée, {case}")
        result[case] = dict(component=component, description=description, intensity=intensity,
                            general_time=time, general_phase=phase)
    need(result.keys() == set(CASES), "Descriptions génériques incomplètes")
    return result


def blocks(system):
    children = system.findall("Block")
    out = {block.attrib["SID"]: block for block in children}
    need(len(out) == len(children), "Identifiant de bloc répété")
    return out


def params(block):
    return {entry.get("Name"): entry.text for entry in block.findall("InstanceData/P")}


def prop(block, name):
    return block.findtext(f'P[@Name="{name}"]')


def nets(system):
    return {frozenset(item.text for item in line.iter("P") if item.get("Name") in ("Src", "Dst"))
            for line in system.findall("Line")}


def connected(lines, *ports):
    need(any(set(ports) <= link for link in lines), f"Connexion absente, {' / '.join(ports)}")


def unique_sid(block_map, predicate):
    matches = [sid for sid, block in block_map.items() if predicate(block)]
    need(len(matches) == 1, "Bloc de routage absent ou ambigu")
    return matches[0]


def routing(main, workspace):
    root = blocks(main)
    exports = blocks(workspace)
    main_lines = nets(main)
    export_lines = nets(workspace)
    result = {}
    for name, (sensor, converter, tag, port, variable) in CHANNELS.items():
        goto = unique_sid(root, lambda b: b.get("BlockType") == "Goto" and prop(b, "GotoTag") == tag)
        source = unique_sid(root, lambda b: b.get("BlockType") == "From" and prop(b, "GotoTag") == tag
                            and any({f'{b.get("SID")}#out:1', f"462#in:{port}"} <= line for line in main_lines))
        inlet = unique_sid(exports, lambda b: b.get("BlockType") == "Inport" and prop(b, "Port") == port)
        sink = unique_sid(exports, lambda b: b.get("BlockType") == "ToWorkspace"
                          and prop(b, "VariableName") == variable)
        outlet = "2" if name.startswith("MFS") else "1"
        connected(main_lines, f"{sensor}#rconn:{outlet}", f"{converter}#lconn:1")
        connected(main_lines, f"{converter}#out:1", f"{goto}#in:1")
        connected(main_lines, f"{source}#out:1", f"462#in:{port}")
        connected(export_lines, f"{inlet}#out:1", f"{sink}#in:1")
        sensor_params = params(root[sensor])
        if outlet == "2":
            need(sensor_params["mass_flow_measure"] == "true", "MFS4 ne mesure plus le débit massique")
        else:
            need(sensor_params["pressure"] == "true", f"Mesure de pression désactivée, {name}")
        units = root[converter].findtext('InstanceData/P[@Name="Unit"]')
        result[name] = dict(sensor=sensor, converter=converter, converter_unit=units, tag=tag,
                            workspace_input=int(port), workspace_variable=variable, workspace_sink=sink)
    for pair in (("239#lconn:1", "51#lconn:1"), ("239#rconn:1", "318#lconn:1"),
                 ("241#rconn:1", "239#lconn:2"), ("196#rconn:1", "108#lconn:1")):
        connected(main_lines, *pair)
    return result


def inspect_model(raw, label):
    seal = sha256(raw).hexdigest()
    need(seal == MODEL_SEALS[label], f"Modèle archivé différent, {label}")
    with ZipFile(BytesIO(raw)) as model:
        xml = {name: model.read(f"simulink/systems/system_{name}.xml") for name in ("root", "12", "462")}
        main, control, workspace = (ET.fromstring(xml[name]) for name in xml)
        config = ET.fromstring(model.read("simulink/configSet0.xml"))
        core = ET.fromstring(model.read("metadata/coreProperties.xml"))
    state = blocks(main)
    date_fields = {child.tag.split("}")[-1]: child.text for child in core}
    cfg = {item.attrib.get("Name"): item.text for item in config.iter("P")}
    net = nets(main)
    connected(net, "213#rconn:1", "218#lconn:1")
    connected(net, "218#rconn:1", "200#lconn:1")
    result = dict(sha256=seal,
                  metadata={name: date_fields[name] for name in ("modified", "revision", "version")},
                  saved_config={name: cfg[name] for name in ("StartTime", "StopTime", "SolverName", "FixedStep", "LoadInitialState")},
                  channels=routing(main, workspace), workspace_xml_sha256=sha256(xml["462"]).hexdigest(),
                  downstream_control_xml_sha256=sha256(xml["12"]).hexdigest(),
                  gas_properties={k: params(state["4"])[k] for k in ("gas_spec", "R", "R_unit", "Z")},
                  c1_ramp_241={k: params(state["241"])[k] for k in ("start_time", "start_time_unit", "slope", "slope_unit",
                                                                       "initial_output", "initial_output_unit")},
                  downstream_ramp_439={k: params(blocks(control)["439"])[k] for k in ("start", "slope", "InitialOutput")},
                  g3_restriction_213={k: params(state["213"])[k] for k in ("restriction_type", "restriction_area", "restriction_area_unit")})
    if "541" in state:
        connected(net, "541#rconn:1", "213#lconn:2")
        result["g3_step_541"] = {k: params(state["541"])[k] for k in ("step_time", "step_time_unit", "initial_value",
                                                                     "initial_value_unit", "final_value", "final_value_unit")}
    return result, state, net


def inspect_scripts(contents):
    sources = {path: raw.decode("utf-8-sig", errors="replace") for path, raw in contents.items()}
    launch = sources[NOMINAL + "models_launcher.m"]
    export = sources[NOMINAL + "save_model_data_down.m"]
    for channel, (*_, variable) in CHANNELS.items():
        need(f"simOutDown.{variable}.Data" in export and f"'{channel}'" in export, f"Export nominal incomplet, {channel}")
    need("simOutDown.pressure_sensor1.Time" in export and "normality_gest_down.csv" in export
         and "simOutDown = sim(modelDown)" in launch, "Chaîne d’exécution nominale différente")
    references = {case: sorted(path for path, text in sources.items() if re.search(case, text, re.I)) for case in CASES}
    return dict(script_sha256={path: sha256(raw).hexdigest() for path, raw in sorted(contents.items())},
                target_case_references=references,
                launcher_has_nominal_down_model="modelDown = 'Normal_HNetwork_gest_down'" in launch,
                launcher_sets_ode14x_and_down_step_0_9="'Solver', 'ode14x'" in launch and "steps  = {'0.9'" in launch)


def audit(path):
    need(path.stat().st_size == ARCHIVE_BYTES, "Taille différente de l’archive D01")
    with ZipFile(path) as archive:
        members, homonyms = catalogue(archive.infolist())
        scripts = {name for name in archive.namelist() if PurePosixPath(name).suffix in {".m", ".asv", ".mlx", ".py"}}
        need(scripts == SCRIPTS, "Inventaire des scripts différent")
        manifests = sorted(name for name in archive.namelist() if PurePosixPath(name).suffix.lower()
                           in {".json", ".yaml", ".yml", ".toml", ".ini", ".mat", ".manifest"})
        docs = read_metadata(archive, DOC)
        script_report = inspect_scripts({name: read_metadata(archive, name) for name in scripts})
        model_results = {label: inspect_model(read_metadata(archive, member), label) for label, member in MODEL_PATHS.items()}
    nominal, nominal_blocks, nominal_nets = model_results["nominal"]
    anomalous, anomalous_blocks, anomalous_nets = model_results["anomalous"]
    common = ("channels", "workspace_xml_sha256", "downstream_control_xml_sha256", "gas_properties", "c1_ramp_241",
              "downstream_ramp_439")
    need(all(nominal[key] == anomalous[key] for key in common), "Canaux ou commande nominale différente")
    need(anomalous_blocks.keys() - nominal_blocks.keys() == {"541"} and nominal_nets <= anomalous_nets,
         "Modification de topologie inattendue")
    need(anomalous_nets - nominal_nets == {frozenset({"541#rconn:1", "213#lconn:2"})}, "Connexion nouvelle différente")
    step = anomalous["g3_step_541"]
    restriction = nominal["g3_restriction_213"]
    need(step["final_value_unit"] == restriction["restriction_area_unit"]
         and Decimal(step["final_value"]) == Decimal(restriction["restriction_area"]),
         "Aire finale de G3 différente de la valeur nominale")
    return dict(schema="gazflow-r12-command-provenance/v1", archive_bytes=ARCHIVE_BYTES,
                archive_sha256_declared_by_d01=ARCHIVE_DECLARED_SHA256, readme_sha256=sha256(docs).hexdigest(),
                inventory=members, same_stem_start_transient=homonyms, readme_named_families=declared_scenarios(docs.decode("utf-8-sig")),
                candidate_structured_metadata_members=manifests, scripts=script_report,
                models={label: result[0] for label, result in model_results.items()},
                conclusion={"leakG3": "documentary_candidate_without_execution_binding",
                            "startdelayC1": "no_archived_c1_change_or_execution_binding"})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    try:
        result = audit(args.archive)
    except (ValueError, KeyError, TypeError, OSError, BadZipFile, ET.ParseError) as error:
        print(json.dumps({"status": "incomplete", "reason": str(error)}, ensure_ascii=False))
        return 2
    print(json.dumps(result, indent=2, ensure_ascii=False, allow_nan=False))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
