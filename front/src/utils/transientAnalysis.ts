import type { NetworkDocument, TransientStep } from '../services/apiV2';
import type { ComparisonRun } from './transientComparison';
import { checkedPressureLimits, coverageLabel } from './transientComparison';

export type AnalysisNetwork = NetworkDocument['network'];
export type ObjectRef = { kind: 'node' | 'edge' | 'station' | 'network'; id: string };
export const objectKey = (object: ObjectRef) => JSON.stringify([object.kind, object.id]);

type Measure = {
  label: string;
  unit: string;
  kind: ObjectRef['kind'];
  read: (step: TransientStep, id: string) => number | undefined;
  ids: (step: TransientStep) => string[];
};
type NumericFields = 'pressure_pa_abs' | 'temperature_k' | 'inlet_mass_flow_kg_s' | 'outlet_mass_flow_kg_s'
  | 'inlet_normal_flow_m3_s' | 'outlet_normal_flow_m3_s' | 'outlet_energy_flow_w';

function field(label: string, unit: string, kind: ObjectRef['kind'], key: NumericFields): Measure {
  return { label, unit, kind, read: (step, id) => step[key]?.[id], ids: step => Object.keys(step[key] ?? {}) };
}

export const measures = {
  pressure: field('Pression nodale absolue', 'Pa abs', 'node', 'pressure_pa_abs'),
  temperature: field('Température nodale', 'K', 'node', 'temperature_k'),
  inlet: field('Débit massique entrant', 'kg/s', 'edge', 'inlet_mass_flow_kg_s'),
  outlet: field('Débit massique sortant', 'kg/s', 'edge', 'outlet_mass_flow_kg_s'),
  normalInlet: field('Débit volumique normal entrant', 'm³/s normal', 'edge', 'inlet_normal_flow_m3_s'),
  normalOutlet: field('Débit volumique normal sortant', 'm³/s normal', 'edge', 'outlet_normal_flow_m3_s'),
  energy: field('Puissance énergétique sortante', 'W', 'edge', 'outlet_energy_flow_w'),
  delivered: {
    label: 'Débit fourni par la station', unit: 'kg/s', kind: 'station',
    read: (step, id) => step.compressor_stations?.[id]?.m_out_kg_s,
    ids: step => Object.keys(step.compressor_stations ?? {}),
  },
  fuel: {
    label: 'Débit de combustible de la station', unit: 'kg/s', kind: 'station',
    read: (step, id) => step.compressor_stations?.[id]?.fuel_kg_s,
    ids: step => Object.keys(step.compressor_stations ?? {}),
  },
  stock: {
    label: 'Stock de gaz du réseau', unit: 'kg', kind: 'network',
    read: step => step.linepack_kg, ids: () => ['Réseau'],
  },
} satisfies Record<string, Measure>;

export type MeasureId = keyof typeof measures;
export const measureIds = Object.keys(measures) as MeasureId[];
export const observedNumber = (value: number | null | undefined): number | null =>
  typeof value === 'number' && Number.isFinite(value) ? value : null;

export function measuredObjects(steps: readonly TransientStep[], measure: MeasureId): string[] {
  return [...new Set(steps.flatMap(measures[measure].ids))].sort();
}

export type HydraulicPath = { nodes: string[]; edges: { id: string; forward: boolean; length: number }[]; distances: number[] };

/** A topological route using the fewest elements. Tie-break by the persisted element identifier. */
export function shortestPath(network: AnalysisNetwork, from: string, to: string): HydraulicPath | undefined {
  const adjacency = new Map(network.nodes.map(node => [node.id, [] as HydraulicPath['edges']]));
  const byId = new Map(network.edges.map(edge => [edge.id, edge]));
  if (!adjacency.has(from) || !adjacency.has(to)) return undefined;
  for (const edge of [...network.edges].sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0)) {
    const length = edge.kind === 'pipe' ? edge.length_m : 0;
    adjacency.get(edge.from)?.push({ id: edge.id, forward: true, length });
    adjacency.get(edge.to)?.push({ id: edge.id, forward: false, length });
  }
  const queue = [from];
  const parent = new Map<string, { node: string; edge: HydraulicPath['edges'][number] } | null>([[from, null]]);
  for (let cursor = 0; cursor < queue.length && !parent.has(to); cursor++) {
    const node = queue[cursor];
    for (const traversal of adjacency.get(node) ?? []) {
      const edge = byId.get(traversal.id)!;
      const next = traversal.forward ? edge.to : edge.from;
      if (parent.has(next)) continue;
      parent.set(next, { node, edge: traversal });
      queue.push(next);
    }
  }
  if (!parent.has(to)) return undefined;
  const nodes = [to];
  const edges: HydraulicPath['edges'] = [];
  for (let link = parent.get(to); link; link = parent.get(link.node)) {
    nodes.push(link.node);
    edges.push(link.edge);
  }
  edges.reverse();
  const distances = [0];
  for (const edge of edges) distances.push(distances.at(-1)! + edge.length);
  return { nodes: nodes.reverse(), edges, distances };
}

type StationMargin = NonNullable<TransientStep['compressor_stations']>[string]['margins'][number];
export const stationMarginUnits: Record<StationMargin['unit'], string> = {
  pascal: 'Pa', kilogram_per_second: 'kg/s', revolution_per_second: 'tr/s', joule_per_kilogram: 'J/kg',
  cubic_meter_per_second: 'm³/s', watt: 'W', newton_meter: 'N·m', ratio: '1',
};

export type ConstraintRow = {
  key: string;
  status: 'violation' | 'active' | 'unresolved';
  label: string;
  object?: ObjectRef;
  time: number;
  first?: number;
  end?: number;
  margin?: number;
  unit?: string;
  source: 'published' | 'accepted' | 'conditional';
  count?: number;
};

const reasonLabels = {
  time_tolerance: 'Intervalle plus large que la tolérance',
  interior_witness: 'Témoin intérieur sans confirmation',
  missing_observation: 'Observation manquante',
};

export function constraintRows(run: ComparisonRun): ConstraintRow[] {
  const groups = new Map<string, ConstraintRow>();
  const firstObservation = (row: ConstraintRow) => {
    const previous = groups.get(row.key);
    if (!previous) { groups.set(row.key, row); return; }
    const first = Math.min(previous.first ?? previous.time, row.first ?? row.time);
    const count = (previous.count ?? 1) + (row.count ?? 1);
    const stricter = (row.margin ?? Infinity) < (previous.margin ?? Infinity) ||
      (row.margin === previous.margin && row.time < previous.time);
    groups.set(row.key, { ...(stricter ? row : previous), first, count });
  };

  const publishedLimits = new Map((run.limits ?? []).map(node => [node.id, node.pressure_bounds_pa_abs]));
  // Only test against the exact normalized network revision, and only at published states.
  for (const step of run.steps) {
    for (const [id, pressure] of Object.entries(step.pressure_pa_abs)) {
      if (observedNumber(pressure) == null) continue;
      const bounds = publishedLimits.get(id);
      for (const [label, bound, sign] of [
        ['Pression sous la borne basse', bounds?.min, 1],
        ['Pression au-dessus de la borne haute', bounds?.max, -1],
      ] as const) {
        if (bound == null) continue;
        const margin = sign * (pressure - bound);
        if (margin >= 0) continue;
        firstObservation({
          key: JSON.stringify(['pressure', id, sign]), label, status: 'violation',
          object: { kind: 'node', id }, time: step.time_s, margin, unit: 'Pa', source: 'published',
        });
      }
    }

    for (const [id, station] of Object.entries(step.compressor_stations ?? {})) {
      // The B06 all-accepted summary takes precedence, including the solver's violation decision.
      if (run.summary?.stations?.[id]) continue;
      for (const margin of station.violated_limits ?? []) {
        firstObservation({
          key: JSON.stringify(['station', id, station.configuration_id, margin.equation, margin.subject, margin.unit]),
          label: stationConstraintLabel(margin.equation, margin.subject),
          status: 'violation', object: { kind: 'station', id }, time: step.time_s,
          margin: margin.value_si, unit: stationMarginUnits[margin.unit], source: 'published',
        });
      }
    }
  }

  const limits = checkedPressureLimits(run.summary);
  const publishedTimes = new Set(run.steps.map(step => step.time_s));
  const recorded = new Set<string>();
  for (const [label, point] of [
    ['Premier dépassement observé', limits?.first_violation],
    ['Marge nodale minimale', limits?.minimum],
  ] as const) {
    if (!point || point.margin_pa >= 0 || (publishedTimes.has(point.time_s) && publishedLimits.has(point.node))) continue;
    const key = JSON.stringify(['pressure-limit', point.node, point.bound, point.time_s]);
    if (recorded.has(key)) continue;
    recorded.add(key);
    groups.set(key, {
      key, status: 'violation', label: label + (point.bound === 'min' ? ' · borne basse' : ' · borne haute'),
      object: { kind: 'node', id: point.node }, time: point.time_s, margin: point.margin_pa, unit: 'Pa', source: 'accepted',
    });
  }

  const pressureExtrema = run.summary?.accepted.node_pressure_pa_abs;
  if (pressureExtrema) {
    for (const kind of ['min', 'max'] as const) {
      const observed = pressureExtrema[kind];
      if (!observed || observed.location === 'network' || !('node' in observed.location)
        || publishedTimes.has(observed.time_s)) continue;
      const id = observed.location.node;
      if (recorded.has(JSON.stringify(['pressure-limit', id, kind, observed.time_s]))) continue;
      const limit = publishedLimits.get(id)?.[kind];
      if (limit == null) continue;
      const margin = kind === 'min' ? observed.value - limit : limit - observed.value;
      if (margin >= 0) continue;
      const key = JSON.stringify(['pressure-extremum', id, kind]);
      groups.set(key, {
        key, status: 'violation',
        label: kind === 'min' ? 'Pression minimale observée sous la borne basse' : 'Pression maximale observée au-dessus de la borne haute',
        object: { kind: 'node', id }, time: observed.time_s, margin, unit: 'Pa', source: 'accepted',
      });
    }
  }

  for (const [id, station] of Object.entries(run.summary?.stations ?? {})) {
    for (const margin of station.margins) {
      if (!margin.violated_steps && !margin.active_steps) continue;
      const key = JSON.stringify(['station', id, margin.configuration_id, margin.equation, margin.subject, margin.unit]);
      groups.set(key, {
        key, status: margin.violated_steps ? 'violation' : 'active',
        label: stationConstraintLabel(margin.equation, margin.subject),
        object: { kind: 'station', id }, time: margin.time_s, first: margin.first_violation_s ?? undefined,
        margin: margin.min_si, unit: stationMarginUnits[margin.unit], source: 'accepted',
        count: margin.violated_steps || margin.active_steps,
      });
    }
  }

  for (const observation of run.monitoring?.unresolved_intervals ?? []) {
    const key = JSON.stringify([observation.event_id, observation.start_time_s, observation.end_time_s, observation.reason]);
    const edge = run.eventActions?.[observation.event_id];
    groups.set(key, {
      key, status: 'unresolved', label: `${observation.event_id} · ${reasonLabels[observation.reason]}`,
      object: edge ? { kind: 'edge', id: edge } : undefined,
      time: observation.start_time_s, end: observation.end_time_s, source: 'conditional',
    });
  }
  return [...groups.values()].sort((a, b) => a.time - b.time || a.key.localeCompare(b.key));
}

function stationConstraintLabel(equation: StationMargin['equation'], subject?: string | null): string {
  const labels: Partial<Record<StationMargin['equation'], string>> = {
    minimum_inlet_pressure: 'Pression minimale d’entrée',
    maximum_outlet_pressure: 'Pression maximale de sortie',
    maximum_inlet_flow: 'Débit maximal d’entrée',
    minimum_inlet_flow: 'Débit minimal d’entrée',
    minimum_speed: 'Vitesse minimale', maximum_speed: 'Vitesse maximale',
    surge: 'Limite de pompage', choke: 'Limite de blocage',
    maximum_power: 'Puissance maximale', maximum_torque: 'Couple maximal',
    maximum_ratio: 'Rapport de compression maximal',
  };
  return [labels[equation] ?? equation.replaceAll('_', ' '), subject].filter(Boolean).join(' · ');
}

export type AnalysisRow = { object: ObjectRef; time: number; values: Partial<Record<MeasureId, number | null>> };

export function analysisRows(
  step: TransientStep, objects: readonly ObjectRef[], columns: readonly MeasureId[],
): AnalysisRow[] {
  return objects.map(object => ({
    object, time: step.time_s,
    values: Object.fromEntries(columns.map(id => [
      id, measures[id].kind === object.kind ? observedNumber(measures[id].read(step, object.id)) : null,
    ])),
  }));
}

/** Exact published values in SI. Empty cells stand for missing observations. */
export function analysisCsv(run: ComparisonRun, rows: readonly AnalysisRow[], columns: readonly MeasureId[]): string {
  const header = ['run_id', 'network_sha256', 'time_s', 'object_kind', 'object_id',
    ...columns.map(id => `${id} [${measures[id].unit}]`)];
  const lines = rows.map(row => [run.runId, run.networkHash, row.time, row.object.kind, row.object.id,
    ...columns.map(id => row.values[id] ?? '')]);
  const quote = (value: string | number) => {
    const text = String(value);
    // Spreadsheet escaping; ordinary CSV values and signed numeric columns stay lossless.
    return `"${(typeof value === 'string' && /^[=+@\-\t\r]/.test(text) ? `'${text}` : text).replaceAll('"', '""')}"`;
  };
  return [header, ...lines].map(row => row.map(quote).join(',')).join('\r\n') + '\r\n';
}

export function comparisonReport(reference: ComparisonRun, variant: ComparisonRun, differences?: string[]) {
  const record = (run: ComparisonRun) => ({
    run_id: run.runId,
    network_sha256: run.networkHash,
    model_stamp: run.modelStamp,
    calendar_origin: run.calendarOrigin,
    status: run.status, reason: run.reason,
    requested_end_s: run.requestedEnd,
    last_accepted_time_s: run.lastAcceptedTime,
    published_step_count: run.steps.length,
    summary: run.summary ?? null,
    nodal_pressure_coverage: run.summary ? coverageLabel(run.summary.accepted.node_pressure_pa_abs.coverage) : null,
    events: run.events ?? null,
    conditional_monitoring: run.monitoring ?? null,
    initial_equilibrium: run.equilibrium ?? null,
  });
  return { reference: record(reference), variant: record(variant), input_differences: differences ?? null };
}

export type ChartPoint = { x: number; y: number | null; label?: string; time?: number };
export type ChartSeries = { name: string; points: ChartPoint[]; style?: 'line' | 'dots' | 'dashed' };

export function machineSeries(run: ComparisonRun, station: string, machine: string, stage: number): ChartSeries[] {
  const points = run.steps.map(step => {
    const point = step.compressor_stations?.[station]?.machines.find(item => item.machine_id === machine && item.stage === stage);
    return point ? {
      x: point.inlet_volume_flow_m3_s, y: point.head_j_kg, time: step.time_s,
      label: `${point.speed_per_s} tr/s`,
    } : { x: NaN, y: null, time: step.time_s };
  });
  const result: ChartSeries[] = [{ name: 'Trajectoire publiée', points }];
  const equipment = run.network?.edges.find(item => item.kind === 'compressor_station' && item.id === station);
  const model = equipment?.kind === 'compressor_station' ? equipment.equipment?.compressors.find(item => item.id === machine) : undefined;
  if (model?.kind !== 'turbo') return result;
  const measured = model.characteristic.map(item => ({
    x: item.inlet_flow_m3_s, y: item.adiabatic_head_j_kg, label: `${item.speed_per_s} tr/s`,
  }));
  if (measured.length) result.push({ name: 'Points déclarés de la caractéristique', points: measured, style: 'dots' });
  for (const [name, coefficients, samples] of [
    ['Limite de pompage', model.surge_coefficients, model.surge_line],
    ['Limite de blocage', model.choke_coefficients,
      model.choke_efficiency == null ? [] : model.characteristic.filter(point => point.efficiency === model.choke_efficiency)],
  ] as const) {
    if (coefficients?.length === 3) {
      const domain = [...points, ...measured].map(point => point.x).filter(x => Number.isFinite(x) && x >= 0);
      if (domain.length < 2) continue;
      const lo = domain.reduce((smallest, value) => Math.min(smallest, value), Infinity);
      const hi = domain.reduce((largest, value) => Math.max(largest, value), -Infinity);
      if (lo === hi) continue;
      const [a, b, c] = coefficients;
      result.push({ name: `${name} (modèle)`, style: 'dashed', points: Array.from({ length: 41 }, (_, i) => {
        const x = lo + (hi - lo) * i / 40;
        return { x, y: 1e3 * ((c * x + b) * x + a) };
      }) });
    } else if (samples.length) {
      result.push({ name: `${name} (points déclarés)`, style: 'dots', points: samples.map(point => ({
        x: point.inlet_flow_m3_s, y: point.adiabatic_head_j_kg, label: `${point.speed_per_s} tr/s`,
      })) });
    }
  }
  return result;
}
