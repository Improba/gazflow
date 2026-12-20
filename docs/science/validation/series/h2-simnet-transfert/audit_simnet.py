"""Inventaire des en-têtes et empreintes H2-SimNet, sans lire les valeurs des séries."""

import argparse
import csv
import hashlib
from io import BytesIO
import json
from pathlib import Path
import re
from xml.etree import ElementTree as ET
from zipfile import ZipFile


ARCHIVE_SHA256 = "3886e9457001abe3842d0ca46bb3b744d29ca0c0de50e7a625aa4d5611537c05"
EXPORT = re.compile(r"header = \{([^}]+)\};")
SCENARIOS = ("center", "up")
NOMINAL = 'H2-SimNet-Dataset/MATLAB_SIMSCAPE_Simulation/normality_scenarios/normality_datasets/'
SYSTEM = 'simulink/systems/system_'


def fields(block):
    return {element.get('Name'): element.text for element in block.findall('InstanceData/P')}


def property_of(block, name):
    return block.findtext(f'P[@Name="{name}"]')


def networks(system):
    return [frozenset(port.text for port in line.iter('P') if port.get('Name') in ('Src', 'Dst'))
            for line in system.findall('Line')]


def only(items):
    item, = items
    return item


def peers(lines, port):
    return only(line - {port} for line in lines if port in line)


def sid(port):
    return port.split('#')[0]


def routing(raw, columns, script):
    with ZipFile(BytesIO(raw)) as model:
        root = ET.fromstring(model.read(SYSTEM + 'root.xml'))
        systems = {name.removeprefix(SYSTEM).removesuffix('.xml'): ET.fromstring(model.read(name))
                   for name in model.namelist() if name.startswith(SYSTEM) and name.endswith('.xml')}
        config = ET.fromstring(model.read('simulink/configSet0.xml'))
    root_blocks = {b.get('SID'): b for b in root.findall('Block')}
    root_lines = networks(root)
    result = {}
    for column in columns[1:]:
        flow = column.startswith('MFS')
        number = column.removeprefix('MFS' if flow else 'PS')
        variable = f'{"flow" if flow else "pressure"}_sensor{number}'
        if not re.search(rf'\b{"m" if flow else "s"}{number}\s*=.*\.{variable}\.Data\s*;', script):
            raise ValueError(f'Variable absente de l’exporteur : {column}')
        output = '2' if flow else '1'
        subsystem, sink = only((name, block) for name, system in systems.items()
                               for block in system.findall('Block')
                               if property_of(block, 'VariableName') == variable)
        inlet_port = only(peers(networks(systems[subsystem]), f'{sink.get("SID")}#in:1'))
        inlet = only(block for block in systems[subsystem].findall('Block')
                     if block.get('SID') == sid(inlet_port))
        parent = only(b for b in root_blocks.values()
                      if (system := b.find('System')) is not None
                      and system.get('Ref') == f'system_{subsystem}')
        port = property_of(inlet, 'Port') or '1'
        source = sid(only(peers(root_lines, f'{parent.get("SID")}#in:{port}')))
        tag = property_of(root_blocks[source], 'GotoTag')
        goto = only(b for b in root_blocks.values()
                    if b.get('BlockType') == 'Goto' and property_of(b, 'GotoTag') == tag)
        converter = sid(only(peers(root_lines, f'{goto.get("SID")}#in:1')))
        sensor_port = only(peers(root_lines, f'{converter}#lconn:1'))
        sensor = sid(sensor_port)
        attributes = fields(root_blocks[sensor])
        if sensor_port != f'{sensor}#rconn:{output}' or attributes.get(
                'mass_flow_measure' if flow else 'pressure') != 'true':
            raise ValueError(f'Type de mesure inattendu : {column}')
        result[column] = {'variable': variable, 'tag': tag, 'sensor': sensor,
                          'converter': converter, 'unit': fields(root_blocks[converter]).get('Unit'),
                          'reference': attributes.get('reference'),
                          'gas_connections_left': sorted(peers(root_lines, f'{sensor}#lconn:1')),
                          'gas_connections_right': sorted(peers(root_lines, f'{sensor}#rconn:1')) if flow else []}
    physical = {}
    for key, block in root_blocks.items():
        attributes = fields(block)
        if not attributes.get('SourceFile', '').startswith('foundation.gas.'):
            continue
        physical[key] = {'name': ' '.join(block.get('Name').split()), 'type': attributes['SourceFile'],
                         **{name: attributes[name] for name in ('length', 'length_unit', 'area', 'area_unit',
                                                               'restriction_area', 'restriction_area_unit',
                                                               'restriction_type', 'reservoir_pressure',
                                                               'reservoir_pressure_unit', 'pressure_spec',
                                                               'reservoir_temperature', 'volume', 'volume_unit',
                                                               'R', 'R_unit', 'cp_ref', 'cp_ref_unit', 'gas_spec')
                            if name in attributes}}
    physical_lines = sorted(sorted(port for port in line if sid(port) in physical) for line in root_lines)
    config_fields = {p.get('Name'): p.text for p in config.iter('P')}
    return {'model_sha256': hashlib.sha256(raw).hexdigest(), 'channels': result,
            'configuration': {name: config_fields[name] for name in ('StartTime', 'StopTime', 'SolverName', 'FixedStep')},
            'physical_blocks': physical, 'physical_lines': [line for line in physical_lines if len(line) > 1]}


def audit(archive):
    with archive.open('rb') as handle:
        digest = hashlib.file_digest(handle, 'sha256').hexdigest()
    if digest != ARCHIVE_SHA256:
        raise ValueError(f'Empreinte d’archive différente : {digest}')
    evidence = {'archive_sha256': digest, 'scenarios': {}}
    with ZipFile(archive) as source:
        launcher = source.read(NOMINAL + 'models_launcher.m')
        evidence['launcher_sha256'] = hashlib.sha256(launcher).hexdigest()
        evidence['launcher_solver'] = re.search(r"'Solver',\s*'([^']+)'", launcher.decode()).group(1)
        evidence['launcher_steps_s'] = re.findall(r"'([\d.]+)'", re.search(
            r"steps\s*=\s*\{([^}]+)\}", launcher.decode()).group(1))
        for scenario in SCENARIOS:
            name = scenario.title()
            if (f"model{name} = 'Normal_HNetwork_gest_{scenario}'" not in launcher.decode()
                    or f'simOut{name} = sim(model{name});' not in launcher.decode()
                    or f'save_model_data_{scenario};' not in launcher.decode()):
                raise ValueError(f'Chaîne du lanceur différente : {scenario}')
            entries = []
            script = source.read(next(info for info in source.infolist()
                                      if info.filename.endswith(f'/save_model_data_{scenario}.m')))
            export = EXPORT.search(script.decode()).group(1)
            expected = re.findall(r"'([^']+)'", export)
            for info in source.infolist():
                if not info.filename.endswith(f'/normality_gest_{scenario}.csv'):
                    continue
                with source.open(info) as handle:
                    header = next(csv.reader([handle.readline().decode('utf-8-sig').strip()]))
                entries.append({'member': info.filename, 'offset': info.header_offset,
                                'crc32': f'{info.CRC:08x}', 'bytes': info.file_size, 'header': header,
                                'matches_exporter': header == expected})
            model = routing(source.read(f'{NOMINAL}Normal_HNetwork_gest_{scenario}.slx'), expected, script.decode())
            evidence['scenarios'][scenario] = {'exporter_sha256': hashlib.sha256(script).hexdigest(),
                                                'exporter_header': expected, 'members': entries, 'model': model}
    return evidence


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', type=Path)
    args = parser.parse_args()
    print(json.dumps(audit(args.archive), indent=2, ensure_ascii=False))
