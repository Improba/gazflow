"""Construit un certificat de non-identifiabilité par bilan sur H2-SimNet down."""

import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from xml.etree import ElementTree as ET
from zipfile import ZipFile

MODEL = ('H2-SimNet-Dataset/MATLAB_SIMSCAPE_Simulation/normality_scenarios/'
         'normality_datasets/Normal_HNetwork_gest_down.slx')
WORKSPACE_EXPORT = MODEL.rsplit('/', 1)[0] + '/save_model_data_down.m'
BASE = 'simulink/systems/'
GAS = 'foundation.gas.gas'
PATH_TO_MFS4 = ('55', '47', '48', '239', '49', '309', '106', '221', '172', '111', '196')


def require(condition, failure):
    if not condition:
        raise ValueError(failure)


def parameters(block):
    return {entry.get('Name'): entry.text for entry in block.findall('InstanceData/P')}


def signal_parameter(block, name):
    return block.findtext(f'P[@Name="{name}"]')


def links(system):
    return [frozenset(entry.text for entry in line.iter('P') if entry.get('Name') in ('Src', 'Dst'))
            for line in system.findall('Line')]


def connected(lines, left, right):
    require(any({left, right} <= line for line in lines), f'Connexion manquante {left} vers {right}')


def physical_ports(block):
    raw = parameters(block).get('InternalSimscapePortConfiguration')
    if raw is None:
        return []
    configuration = json.loads(raw)
    sid = block.get('SID')
    return [f'{sid}#{tag}:{index}'
            for side, tag in (('Left', 'lconn'), ('Right', 'rconn'))
            for index, port in enumerate(configuration.get(side, []), 1)
            if port['type'] == GAS]


def verify_null_direction(lines, path_connections):
    # A positive value enters the block at this port, a negative one exits.
    port_delta = {port: sign for out_port, in_port in path_connections
                  for port, sign in ((out_port, -1), (in_port, 1))}
    node_residual = [sum(port_delta.get(port, 0) for port in line) for line in lines]
    require(not any(node_residual), 'Le chemin ne conserve pas le débit sur un nœud')
    block_residual = {}
    for port, delta in port_delta.items():
        sid = port.split('#')[0]
        block_residual[sid] = block_residual.get(sid, 0) + delta
    require({sid: residual for sid, residual in block_residual.items() if residual}
            == {'1': -1, '108': 1}, 'Le chemin modifie le stock du volume de contrôle')
    return max(map(abs, node_residual))


def routing_to_csv(systems, blocks, export):
    root_links, workspace_links = (links(systems[name]) for name in ('root', '462'))
    workspace = {block.get('SID'): block for block in systems['462'].findall('Block')}
    csv_channels = {}
    for number in range(1, 5):
        tag = f'M{number}'
        variable = f'flow_sensor{number}'
        require(f'm{number} = simOutDown.{variable}.Data;' in export, f'Export absent pour {tag}')
        goto = next(sid for sid, block in blocks.items() if block.get('BlockType') == 'Goto'
                    and signal_parameter(block, 'GotoTag') == tag)
        variable_sink = next(sid for sid, block in workspace.items()
                             if signal_parameter(block, 'VariableName') == variable)
        port = next(sid for sid, block in workspace.items() if block.get('BlockType') == 'Inport'
                    and signal_parameter(block, 'Port') == str(12 + number))
        connected(workspace_links, f'{port}#out:1', f'{variable_sink}#in:1')
        readout = next(sid for sid, block in blocks.items() if block.get('BlockType') == 'From'
                       and signal_parameter(block, 'GotoTag') == tag
                       and any({f'{sid}#out:1', f'462#in:{12 + number}'} <= line for line in root_links))
        connected(root_links, f'{readout}#out:1', f'462#in:{12 + number}')
        converter = next(edge for line in root_links if f'{goto}#in:1' in line
                         for edge in line if '#out:1' in edge).split('#')[0]
        flowmeter = next(edge for line in root_links if f'{converter}#lconn:1' in line
                         for edge in line if '#rconn:2' in edge).split('#')[0]
        require(parameters(blocks[flowmeter]).get('mass_flow_measure') == 'true',
                f'Pas de mesure massique pour {tag}')
        csv_channels[f'MFS{number}'] = flowmeter
    require("'MFS1','MFS2','MFS3','MFS4'" in ''.join(export.split()), 'Entête CSV incompatible')
    return csv_channels


def inspect(archive_path):
    with ZipFile(archive_path) as archive:
        payload = archive.read(MODEL)
        export = archive.read(WORKSPACE_EXPORT).decode('utf-8-sig')
    with ZipFile(BytesIO(payload)) as model:
        systems = {name: ET.fromstring(model.read(f'{BASE}system_{name}.xml'))
                   for name in ('root', '462')}
    root = systems['root']
    blocks = {block.get('SID'): block for block in root.findall('Block')}
    flows = routing_to_csv(systems, blocks, export)
    require(flows == {'MFS1': '311', 'MFS2': '210', 'MFS3': '218', 'MFS4': '196'},
            'Affectation des débitmètres incompatible')
    gas_ports = {sid: physical_ports(block) for sid, block in blocks.items()}
    flow_path = [('1#lconn:1', '55#lconn:1')]
    for start, end in zip(PATH_TO_MFS4, PATH_TO_MFS4[1:]):
        flow_path.append((gas_ports[start][1], gas_ports[end][0]))
    flow_path.append(('196#rconn:1', '108#lconn:1'))
    root_links = links(root)
    for a, b in flow_path:
        connected(root_links, a, b)
    node_equation_error = verify_null_direction(root_links, flow_path)
    require(set(PATH_TO_MFS4).isdisjoint(flows[key] for key in ('MFS1', 'MFS2', 'MFS3')),
            'Le chemin perturbe un débit mesuré')

    for a, b in (('213#rconn:1', '218#lconn:1'), ('218#rconn:1', '200#lconn:1'),
                 ('312#rconn:1', '311#lconn:1'), ('311#rconn:1', '316#lconn:1'),
                 ('210#rconn:1', '205#lconn:1'), ('222#rconn:1', '224#lconn:1'),
                 ('215#rconn:1', '217#lconn:1'), ('108#rconn:1', '195#lconn:1'),
                 ('109#lconn:1', '172#lconn:1'), ('402#lconn:1', '172#rconn:1'),
                 ('52#lconn:1', '431#lconn:1')):
        connected(root_links, a, b)

    sources = {sid: parameters(block)['source_type'] for sid, block in blocks.items()
               if parameters(block).get('SourceFile') == 'foundation.gas.sources.pressure_source'}
    require(set(sources) == {'55', '111', '239'}, 'Sources de pression non reconnues')
    require(not any('mass_flow_source' in fields.get('SourceFile', '')
                    for fields in map(parameters, blocks.values())), 'Source massique présente')
    pressure = {sid: parameters(block) for sid, block in blocks.items()
                if parameters(block).get('SourceFile') == 'foundation.gas.sensors.pressure_temperature_sensor'}
    require(len(pressure) == 12 and all(item.get('pressure') == 'true'
                                       and item.get('temperature') == 'false' for item in pressure.values()),
            'Configuration pression/température incompatible')
    pipes = {}
    for sid, block in blocks.items():
        fields = parameters(block)
        if fields.get('SourceFile') != 'foundation.gas.elements.pipe':
            continue
        require((fields['length_unit'], fields['area_unit'], fields['dynamic_compressibility'])
                == ('m', 'm^2', 'true'), 'Conduite incompatible')
        pipes[sid] = {'name': block.get('Name'), 'length_m': float(fields['length']),
                      'section_m2': float(fields['area']),
                      'volume_m3': float(fields['length']) * float(fields['area'])}
    require(set(pipes) == {'47', '48', '49', '106', '108', '221', '309'}, 'Ensemble de conduites incompatible')
    chamber = parameters(blocks['205'])
    require(chamber['volume_unit'] == 'm^3', 'Unité du volume de la chambre incompatible')
    properties = parameters(blocks['4'])
    return {
        'model_member': MODEL,
        'model_sha256': sha256(payload).hexdigest(),
        'csv_flows': flows,
        'source_pressure_modes': sources,
        'no_temperature_exports': True,
        'volume_chamber_m3': float(chamber['volume']),
        'pipes': pipes,
        'volume_upstream_mfs4_excluding_chamber_m3': sum(value['volume_m3'] for sid, value in pipes.items()
                                                         if sid != '108'),
        'unmetered_branches': {'G4': ['222', '224'], 'G6': ['215', '217']},
        'upstream_reservoir': '1',
        'downstream_reservoir_after_p6': '195',
        'gas_parameters': {key: properties[key] for key in ('gas_spec', 'R', 'R_unit', 'Z')},
        'null_direction': {'path': PATH_TO_MFS4, 'connections': flow_path,
                           'end_outside_upstream_volume': '108#lconn:1',
                           'delta_mfs4_kg_s': 1, 'delta_mfs1_mfs2_mfs3_kg_s': [0, 0, 0],
                           'delta_stock_derivative_kg_s': 0, 'max_node_equation_error_kg_s': node_equation_error},
    }


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', type=Path)
    args = parser.parse_args()
    print(json.dumps(inspect(args.archive), indent=2, allow_nan=False))
