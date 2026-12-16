import type { NetworkDocument } from 'src/services/apiV2';

export type Network = NetworkDocument['network'];
export type NetworkNode = Network['nodes'][number];
export type NetworkEdge = Network['edges'][number];
export type EdgeKind = NetworkEdge['kind'];
export type Coordinates = NonNullable<NetworkNode['coordinates']>;
export type Target = { type: 'node' | 'edge'; id: string };

export const nodeKinds = [
  { value: 'entry', label: 'Entrée' }, { value: 'exit', label: 'Sortie' },
  { value: 'interior', label: 'Nœud intérieur' },
] as const;

export const edgeKinds = [
  { value: 'pipe', label: 'Conduite' }, { value: 'short_pipe', label: 'Raccord court' },
  { value: 'valve', label: 'Vanne' }, { value: 'check_valve', label: 'Clapet anti-retour' },
  { value: 'resistor', label: 'Résistance' }, { value: 'regulator', label: 'Régulateur' },
  { value: 'cv_valve', label: 'Vanne à coefficient Cv' },
  { value: 'compressor_station', label: 'Station de compression' },
] as const satisfies readonly { value: EdgeKind; label: string }[];

export const edgeLabel = (kind: EdgeKind) => edgeKinds.find(item => item.value === kind)?.label ?? kind;

export function cloneNetwork(network: Network): Network {
  return JSON.parse(JSON.stringify(network)) as Network;
}

function object(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

export function parseDraft(text: string): Network {
  const value: unknown = JSON.parse(text);
  if (!object(value) || !Array.isArray(value.nodes) || !Array.isArray(value.edges)
      || (value.gas_sources !== undefined && !object(value.gas_sources))
      || !value.nodes.every(node => object(node) && typeof node.id === 'string'
        && nodeKinds.some(({ value }) => value === node.kind))
      || !value.edges.every(edge => object(edge) && typeof edge.id === 'string'
        && typeof edge.from === 'string' && typeof edge.to === 'string'
        && edgeKinds.some(({ value }) => value === edge.kind))) {
    throw new Error('Choisir un objet réseau typé avec des tableaux nodes et edges.');
  }
  return value as Network;
}

function allIds(network: Network) {
  return new Set([...network.nodes, ...network.edges].map(item => item.id));
}

export function nextId(network: Network, prefix: string): string {
  const ids = allIds(network);
  let index = 1;
  while (ids.has(`${prefix}-${index}`)) index++;
  return `${prefix}-${index}`;
}

export function checkNewId(network: Network, id: string) {
  if (!id.trim() || id.trim() !== id) throw new Error('Saisir un identifiant sans blancs aux extrémités.');
  if (allIds(network).has(id)) throw new Error(`L’identifiant « ${id} » est déjà utilisé.`);
}

export function newEdge(kind: EdgeKind, id: string, from: string, to: string): NetworkEdge {
  const ports = { id, from, to };
  switch (kind) {
    // Values supplied by the inspector before adding an element.
    case 'pipe': return { ...ports, kind, length_m: 0, diameter_m: 0, roughness_m: 0 };
    case 'resistor': return { ...ports, kind, resistance: { model: 'fixed_loss', pressure_loss_pa: 0 } };
    case 'cv_valve': return { ...ports, kind, cv: 0 };
    default: return { ...ports, kind };
  }
}

export function putNode(network: Network, node: NetworkNode): Network {
  const exists = network.nodes.some(item => item.id === node.id);
  if (!exists) checkNewId(network, node.id);
  return { ...network, nodes: exists
    ? network.nodes.map(item => item.id === node.id ? node : item) : [...network.nodes, node] };
}

export function putEdge(network: Network, edge: NetworkEdge): Network {
  const exists = network.edges.some(item => item.id === edge.id);
  if (!exists) checkNewId(network, edge.id);
  if (edge.from === edge.to || ![edge.from, edge.to].every(id => network.nodes.some(node => node.id === id))) {
    throw new Error('Sélectionner deux nœuds distincts dans le réseau.');
  }
  return { ...network, edges: exists
    ? network.edges.map(item => item.id === edge.id ? edge : item) : [...network.edges, edge] };
}

export function removeTarget(network: Network, target: Target): Network {
  if (target.type === 'edge') return { ...network, edges: network.edges.filter(edge => edge.id !== target.id) };
  if (network.edges.some(edge => edge.from === target.id || edge.to === target.id
      || (edge.kind === 'compressor_station' && edge.fuel_gas_node === target.id))) {
    throw new Error('Débrancher les ouvrages et les alimentations de station avant de retirer ce nœud.');
  }
  if (Object.hasOwn(network.gas_sources ?? {}, target.id)) {
    throw new Error('Ce nœud porte une source de gaz. Retirer sa recette dans les attributs avancés.');
  }
  return { ...network, nodes: network.nodes.filter(node => node.id !== target.id) };
}

/** Split a pipe in place. The incoming section retains the original identifier and rating. */
export function splitPipe(
  network: Network, pipeId: string, nodeId: string, secondId: string, fraction: number,
): Network {
  checkNewId(network, nodeId);
  checkNewId(network, secondId);
  if (nodeId === secondId) throw new Error('Le nœud et la seconde section doivent avoir des identifiants distincts.');
  if (!(fraction > 0 && fraction < 1)) throw new Error('La séparation doit se situer entre 0 et 100 %.');
  const pipe = network.edges.find(item => item.id === pipeId);
  if (pipe?.kind !== 'pipe') throw new Error('Sélectionner une conduite à séparer.');
  const a = network.nodes.find(node => node.id === pipe.from);
  const b = network.nodes.find(node => node.id === pipe.to);
  if (!a || !b || !(pipe.length_m > 0)) throw new Error('Les extrémités et la longueur doivent être valides.');
  const x = pipe.length_m * fraction;
  if (!(x > 0 && x < pipe.length_m)) throw new Error('La séparation est trop proche d’une extrémité.');
  const node: NetworkNode = {
    id: nodeId, kind: 'interior', elevation_m: a.elevation_m + (b.elevation_m - a.elevation_m) * fraction,
  };
  if (a.coordinates && b.coordinates) {
    const delta = ((b.coordinates.longitude_deg - a.coordinates.longitude_deg + 540) % 360) - 180;
    node.coordinates = {
      longitude_deg: ((a.coordinates.longitude_deg + delta * fraction + 540) % 360) - 180,
      latitude_deg: a.coordinates.latitude_deg + (b.coordinates.latitude_deg - a.coordinates.latitude_deg) * fraction,
    };
  }
  return {
    ...network,
    nodes: [...network.nodes, node],
    edges: network.edges.flatMap(edge => edge.id === pipeId ? [
      { ...pipe, to: nodeId, length_m: x },
      { ...pipe, id: secondId, from: nodeId, length_m: pipe.length_m - x },
    ] : [edge]),
  };
}

export type NetworkIssue = { message: string; target?: Target; blocking: boolean };

export function diagnoseNetwork(network: Network, pressureReferences: readonly string[]): NetworkIssue[] {
  const issues: NetworkIssue[] = [];
  const add = (message: string, target?: Target, blocking = true) => issues.push({ message, target, blocking });
  const nodes = new Map(network.nodes.map(node => [node.id, node]));
  const neighbors = new Map(network.nodes.map(node => [node.id, [] as string[]]));
  const ids = new Set<string>();
  const checkId = (target: Target) => {
    if (!target.id.trim()) add('Identifiant manquant.', target);
    if (ids.has(target.id)) add(`Identifiant « ${target.id} » en double.`, target);
    ids.add(target.id);
  };
  const bounds = (value: { min?: number; max?: number } | undefined, name: string, target: Target, absolute = false) => {
    if (!value) return;
    if ([value.min, value.max].some(x => x !== undefined && (!Number.isFinite(x) || (absolute && x <= 0)))) {
      add(`${name} : ${absolute ? 'saisir des pressions absolues strictement positives' : 'saisir des bornes numériques'}.`, target);
    }
    if (value.min != null && value.max != null && value.min > value.max) {
      add(`${name} : la borne basse dépasse la borne haute.`, target);
    }
  };
  if (!network.nodes.length) add('Ajouter au moins un nœud.');
  for (const node of network.nodes) {
    const target = { type: 'node' as const, id: node.id };
    checkId(target);
    if (!Number.isFinite(node.elevation_m)) add('Altitude numérique requise.', target);
    const c = node.coordinates;
    if (c && !(Math.abs(c.longitude_deg) <= 180 && Math.abs(c.latitude_deg) <= 90)) {
      add('Longitude ou latitude hors domaine.', target);
    }
    bounds(node.pressure_bounds_pa_abs, 'Pression nodale', target, true);
    bounds(node.mass_flow_bounds_kg_s, 'Débit du nœud', target);
  }
  for (const id of Object.keys(network.gas_sources ?? {})) {
    if (nodes.get(id)?.kind !== 'entry') add('La recette de gaz doit être rattachée à une entrée.', { type: 'node', id });
  }
  for (const edge of network.edges) {
    const target = { type: 'edge' as const, id: edge.id };
    checkId(target);
    if (!nodes.has(edge.from) || !nodes.has(edge.to) || edge.from === edge.to) {
      add('Raccorder l’ouvrage à deux nœuds distincts du réseau.', target);
    } else {
      neighbors.get(edge.from)?.push(edge.to);
      neighbors.get(edge.to)?.push(edge.from);
    }
    bounds(edge.mass_flow_bounds_kg_s, 'Débit de l’ouvrage', target);
    if (edge.kind === 'pipe') {
      if (!(Number.isFinite(edge.length_m) && edge.length_m > 0
          && Number.isFinite(edge.diameter_m) && edge.diameter_m > 0
          && Number.isFinite(edge.roughness_m) && edge.roughness_m >= 0)) {
        add('Longueur et diamètre positifs, rugosité positive ou nulle.', target);
      }
      bounds({ max: edge.pressure_max_pa_abs }, 'Pression maximale de la conduite', target, true);
    }
    if (edge.kind === 'regulator') bounds(edge.differential_bounds_pa, 'Pression différentielle du régulateur', target);
    if (edge.kind === 'compressor_station' && edge.fuel_gas_node && !nodes.has(edge.fuel_gas_node)) {
      add('Raccorder l’alimentation en gaz combustible à un nœud du réseau.', target);
    }
  }
  const references = new Set(pressureReferences);
  const pending = new Set(nodes.keys());
  let components = 0;
  while (pending.size) {
    const id = pending.values().next().value as string;
    pending.delete(id);
    const component = [id];
    for (let cursor = 0; cursor < component.length; cursor++) {
      for (const next of neighbors.get(component[cursor]) ?? []) {
        if (pending.delete(next)) component.push(next);
      }
    }
    const label = component.length === 1 ? id : `${id} et ${component.length - 1} autre(s) nœud(s)`;
    if (components++) add(`Composante séparée (${label}). Raccorder ses nœuds au réseau.`, { type: 'node', id });
    if (!component.some(node => references.has(node))) {
      add(`Composante sans référence de pression choisie (${label}).`, { type: 'node', id }, false);
    }
  }
  return issues;
}

export type RevisionChange = {
  key: string;
  type: 'Nœud' | 'Ouvrage' | 'Gaz source';
  id: string;
  change: 'Ajouté' | 'Retiré' | 'Modifié';
  fields: string[];
};

function stable(input: unknown): string {
  if (Array.isArray(input)) return `[${input.map(stable).join(',')}]`;
  if (object(input)) return `{${Object.keys(input).filter(key => input[key] !== undefined).sort().map(key =>
    `${JSON.stringify(key)}:${stable(input[key])}`).join(',')}}`;
  return JSON.stringify(input) ?? '';
}

function index(items: readonly { id: string }[]) {
  return new Map<string, object>(items.map(item => [item.id, item]));
}

export function compareRevisions(before: Network, after: Network): RevisionChange[] {
  const compare = (type: RevisionChange['type'], a: Map<string, object>, b: Map<string, object>) => {
    const changes: RevisionChange[] = [];
    for (const id of [...new Set([...a.keys(), ...b.keys()])].sort()) {
      const first = a.get(id) as Record<string, unknown> | undefined;
      const second = b.get(id) as Record<string, unknown> | undefined;
      const key = `${type}:${id}`;
      if (!first || !second) {
        changes.push({ key, type, id, change: first ? 'Retiré' : 'Ajouté', fields: [] });
      } else {
        const fields = [...new Set([...Object.keys(first), ...Object.keys(second)])]
          .filter(field => stable(first[field]) !== stable(second[field])).sort();
        if (fields.length) changes.push({ key, type, id, change: 'Modifié', fields });
      }
    }
    return changes;
  };
  return [
    ...compare('Nœud', index(before.nodes), index(after.nodes)),
    ...compare('Ouvrage', index(before.edges), index(after.edges)),
    ...compare('Gaz source', new Map(Object.entries(before.gas_sources ?? {})),
      new Map(Object.entries(after.gas_sources ?? {}))),
  ];
}
