import type { NetworkDocument, TransientRequest } from '../services/apiV2';
import { physicalTime, type GasDay, type TimelineTime } from './gasDay';

type Network = NetworkDocument['network'];
type BoundaryProfiles = TransientRequest['boundary_profiles'];
type PointSeries = NonNullable<BoundaryProfiles['pressure_pa_abs']>[string];
type Scheduled = NonNullable<TransientRequest['events']>[number];
type Conditional = NonNullable<TransientRequest['conditional_events']>[number];
type Action = Conditional['action'];

export type CommandKind = 'open' | 'close' | 'pressure' | 'capacity' | 'stop_station' | 'bypass_station';
export type CommandDraft = { element: string; kind: CommandKind; value?: number };
export type ScheduledDraft = { key: number; time: TimelineTime; command: CommandDraft };
export type ConditionalDraft = {
  key: number;
  id: string;
  measure: 'node_pressure' | 'element_flow';
  sensor: string;
  direction: 'above' | 'below';
  threshold?: number;
  rearm?: number;
  tolerance: number;
  delay: number;
  command: CommandDraft;
};
export type ProfileDraft = {
  key: number;
  node: string;
  quantity: 'pressure_pa_abs' | 'mass_injection_kg_s';
  interpolation: 'step' | 'linear';
  points: { key: number; time: TimelineTime; value?: number }[];
};

export const constituents = [
  'CH4', 'N2', 'CO2', 'C2H6', 'C3H8', 'i-C4H10', 'n-C4H10', 'i-C5H12', 'n-C5H12',
  'n-C6H14', 'n-C7H16', 'n-C8H18', 'n-C9H20', 'n-C10H22', 'H2', 'O2', 'CO', 'H2O', 'H2S', 'He', 'Ar',
] as const;
export type Component = typeof constituents[number];
export type CompositionDraft = {
  key: number;
  node: string;
  time: TimelineTime;
  fractions: { key: number; component: Component; percent?: number }[];
};
export type ScheduleDraft = {
  scheduled: ScheduledDraft[];
  conditional: ConditionalDraft[];
  profiles: ProfileDraft[];
  compositions: CompositionDraft[];
};

export function emptySchedule(): ScheduleDraft {
  return { scheduled: [], conditional: [], profiles: [], compositions: [] };
}

const labels: Record<CommandKind, string> = {
  open: 'Ouvrir', close: 'Fermer', pressure: 'Régler la pression aval',
  capacity: 'Régler le Cv effectif', stop_station: 'Arrêter la station', bypass_station: 'Mettre la station en dérivation',
};

export function actionOptions(kind: Network['edges'][number]['kind'] | undefined, conditional: boolean) {
  if (!kind || kind === 'pipe') return [];
  const actions: CommandKind[] = ['open', 'close'];
  if (kind === 'regulator') actions.push('pressure');
  if (kind === 'cv_valve') actions.push('capacity');
  if (kind === 'compressor_station' && conditional) actions.push('stop_station', 'bypass_station');
  return actions.map(value => ({ value, label: labels[value] }));
}

function command(input: CommandDraft, network: Network, conditional: boolean): Action {
  const edge = network.edges.find(item => item.id === input.element);
  if (!edge || !actionOptions(edge.kind, conditional).some(option => option.value === input.kind)) {
    throw new Error(`Action incompatible avec l’ouvrage ${input.element || 'non choisi'}.`);
  }
  const element_id = edge.id;
  switch (input.kind) {
    case 'open':
    case 'close':
      return { kind: input.kind, element_id };
    case 'pressure':
      return { kind: 'regulate', element_id, regulation: {
        command: 'in_service', pressure_setpoint_pa_abs: value(input.value, 'Consigne de pression', 0, true) * 1e5,
      } };
    case 'capacity':
      return { kind: 'regulate', element_id, regulation: {
        command: 'effective_cv', cv: value(input.value, 'Cv', 0),
      } };
    case 'stop_station':
      return { kind: 'station', element_id, control: { command: 'stopped' } };
    case 'bypass_station':
      return { kind: 'station', element_id, control: { command: 'forced_bypass' } };
  }
}

function value(n: number | undefined, label: string, minimum = -Infinity, strict = false): number {
  if (typeof n !== 'number' || !Number.isFinite(n) || n < minimum || (strict && n === minimum)) {
    throw new Error(`${label} : valeur numérique non admissible.`);
  }
  return n;
}

/** Integrates a profile on its physical time axis, with the last point held to the end. */
export function profileIntegral(series: PointSeries, duration: number): number {
  return series.points.reduce((sum, point, index) => {
    const next = series.points[index + 1];
    const end = next?.time_s ?? duration;
    const mean = next && series.interpolation === 'linear' ? (point.value + next.value) / 2 : point.value;
    return sum + (end - point.time_s) * mean;
  }, 0);
}

export function boundarySeries(profile: ProfileDraft, duration: number, day?: GasDay): PointSeries {
  const pressure = profile.quantity === 'pressure_pa_abs';
  const points = profile.points.map(point => ({
    time_s: physicalTime(point.time, duration, day),
    value: pressure ? value(point.value, 'Pression en bar absolus', 0, true) * 1e5
      : value(point.value, 'Débit massique en kg/s'),
  })).sort((a, b) => a.time_s - b.time_s);
  if (points[0]?.time_s !== 0 || points.some((point, index) => index > 0 && point.time_s === points[index - 1].time_s)) {
    throw new Error(`Profil ${profile.node || 'sans nœud'} : un premier point à 0 s et des instants distincts sont requis.`);
  }
  return { interpolation: profile.interpolation, points };
}

function composition(recipe: CompositionDraft) {
  const fractions = new Map<Component, number>();
  for (const entry of recipe.fractions) {
    if (fractions.has(entry.component)) throw new Error(`Constituant répété : ${entry.component}.`);
    const percent = value(entry.percent, `Fraction de ${entry.component}`, 0);
    if (percent > 100) throw new Error(`Fraction supérieure à 100 % : ${entry.component}.`);
    fractions.set(entry.component, percent / 100);
  }
  const vector = constituents.map(name => fractions.get(name) ?? 0);
  if (Math.abs(vector.reduce((sum, part) => sum + part, 0) - 1) > 1e-12) {
    throw new Error('La somme des fractions molaires doit valoir 100 %.');
  }
  return vector;
}

export function compileSchedule(
  draft: ScheduleDraft, network: Network, duration: number, day?: GasDay,
) {
  const nodes = new Set(network.nodes.map(node => node.id));
  const sources = new Set(network.nodes.filter(node => node.kind === 'entry').map(node => node.id));
  const edges = new Set(network.edges.map(edge => edge.id));
  const events: Scheduled[] = draft.scheduled.map(item => {
    const time_s = physicalTime(item.time, duration, day);
    const action = command(item.command, network, false);
    if (action.kind === 'station') throw new Error('La commande de station exige un événement conditionnel.');
    return action.kind === 'regulate'
      ? { time_s, element_id: action.element_id, action: action.kind, regulation: action.regulation }
      : { time_s, element_id: action.element_id, action: action.kind };
  }).sort((a, b) => a.time_s - b.time_s || a.element_id.localeCompare(b.element_id, 'fr'));
  if (new Set(events.map(item => JSON.stringify([item.time_s, item.element_id]))).size !== events.length) {
    throw new Error('Deux commandes programmées ciblent le même ouvrage au même instant.');
  }

  const conditional_events: Conditional[] = draft.conditional.map(item => {
    const pressure = item.measure === 'node_pressure';
    if (!(pressure ? nodes : edges).has(item.sensor)) throw new Error(`Mesure inconnue : ${item.sensor || 'non choisie'}.`);
    const id = item.id.trim();
    if (!id) throw new Error('Nommer chaque événement conditionnel.');
    const convert = (n: number | undefined) => pressure ? value(n, 'Seuil de pression', 0, true) * 1e5
      : value(n, 'Seuil de débit');
    const threshold = convert(item.threshold);
    const rearm = item.rearm === undefined ? undefined : convert(item.rearm);
    if (rearm !== undefined && (item.direction === 'above' ? rearm > threshold : rearm < threshold)) {
      throw new Error(`Seuil de réarmement du mauvais côté pour ${id}.`);
    }
    return {
      id,
      quantity: pressure ? { kind: 'node_pressure', node_id: item.sensor }
        : { kind: 'element_flow', element_id: item.sensor },
      direction: item.direction,
      threshold,
      ...(rearm !== undefined ? { rearm_threshold: rearm } : {}),
      time_tolerance_s: value(item.tolerance, 'Tolérance temporelle', 0, true),
      delay_s: value(item.delay, 'Délai de commande', 0),
      action: command(item.command, network, true),
    };
  });
  if (new Set(conditional_events.map(item => item.id)).size !== conditional_events.length) {
    throw new Error('Les événements conditionnels doivent porter des noms distincts.');
  }

  const profiles: Record<ProfileDraft['quantity'], Map<string, PointSeries>> = {
    pressure_pa_abs: new Map(), mass_injection_kg_s: new Map(),
  };
  for (const item of draft.profiles) {
    if (!nodes.has(item.node)) throw new Error(`Nœud de profil inconnu : ${item.node || 'non choisi'}.`);
    if (profiles[item.quantity].has(item.node)) throw new Error(`Profil en double sur ${item.node}.`);
    const other = item.quantity === 'pressure_pa_abs' ? 'mass_injection_kg_s' : 'pressure_pa_abs';
    if (profiles[other].has(item.node)) throw new Error(`Pression et débit sont imposés ensemble sur ${item.node}.`);
    profiles[item.quantity].set(item.node, boundarySeries(item, duration, day));
  }
  const profile_maps: BoundaryProfiles = {
    pressure_pa_abs: Object.fromEntries(profiles.pressure_pa_abs),
    mass_injection_kg_s: Object.fromEntries(profiles.mass_injection_kg_s),
  };

  const knots = new Map<number, Map<string, number[]>>();
  for (const recipe of draft.compositions) {
    if (!sources.has(recipe.node)) throw new Error(`Source de composition inconnue : ${recipe.node || 'non choisie'}.`);
    const time = physicalTime(recipe.time, duration, day);
    const entries = knots.get(time) ?? new Map<string, number[]>();
    if (entries.has(recipe.node)) throw new Error(`Deux compositions pour ${recipe.node} au même instant.`);
    entries.set(recipe.node, composition(recipe));
    knots.set(time, entries);
  }
  const injection_composition_knots = [...knots].sort(([first], [last]) => first - last)
    .map(([time_s, map]) => ({ time_s, injection_composition: Object.fromEntries(map) }));
  return { events, conditional_events, profile_maps, injection_composition_knots };
}
