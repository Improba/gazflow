import type {
  BalanceSummary, NetworkDocument, TransientResponse, TransientStep,
} from '../services/apiV2';

export type ComparisonRun = {
  runId: string;
  networkId?: string;
  networkHash: string;
  modelStamp?: TransientResponse['model_stamp'];
  mesh?: TransientResponse['mesh'];
  calendarOrigin?: TransientResponse['calendar_origin'];
  status: string;
  reason?: string;
  steps: readonly TransientStep[];
  summary?: BalanceSummary | null;
  equilibrium?: TransientResponse['initial_equilibrium'];
  acceptedCount?: number;
  lastAcceptedTime?: number | null;
  requestedEnd?: number;
  network?: NetworkDocument['network'];
  events?: TransientResponse['events'];
  monitoring?: TransientResponse['conditional_monitoring'];
  eventActions?: Record<string, string>;
  eventUnits?: Record<string, string>;
  referenceConditions?: TransientResponse['model_stamp']['model_options']['reference_conditions'];
  limits?: NetworkDocument['network']['nodes'];
};

export type HydraulicExtrema = BalanceSummary['accepted'];
export type Observation = HydraulicExtrema['node_pressure_pa_abs'];
export type Extremum = NonNullable<Observation['max']>;
export type Coverage = Observation['coverage'];

// A file opened from disk can predate the field, or contain an invalid diagnostic.
export function departureCheck(value: TransientResponse['initial_equilibrium']) {
  if (!value || typeof value.is_equilibrium !== 'boolean') return undefined;
  const metrics = [value.scaled_residual, value.relative_mass_imbalance,
    value.max_relative_pressure_mismatch, value.max_relative_density_mismatch];
  return metrics.every(x => Number.isFinite(x) && x >= 0) ? value : undefined;
}

export function batchRun(result: TransientResponse, networkId?: string): ComparisonRun {
  return {
    runId: result.run_id,
    networkId,
    networkHash: result.model_stamp.network_sha256,
    modelStamp: result.model_stamp,
    mesh: result.mesh,
    calendarOrigin: result.calendar_origin,
    status: result.status,
    reason: result.reason,
    steps: result.accepted_steps,
    summary: result.summary,
    equilibrium: departureCheck(result.initial_equilibrium),
    events: result.events,
    monitoring: result.conditional_monitoring,
    referenceConditions: result.model_stamp.model_options?.reference_conditions,
    acceptedCount: result.accepted_step_count,
    lastAcceptedTime: result.last_accepted_time_s,
    requestedEnd: result.summary?.requested_end_s,
  };
}

export function elapsed(value: number): string {
  if (value < 3600) return `${number(value)} s`;
  const hours = Math.floor(value / 3600);
  const minutes = Math.floor((value % 3600) / 60);
  const seconds = value % 60;
  const time = `${hours} h ${String(minutes).padStart(2, '0')}`;
  return seconds ? `${time} min ${number(seconds)} s` : `${time} min`;
}

const numeric = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });

export function number(value: number): string {
  return numeric.format(value);
}

export function locationLabel(location: Extremum['location']): string {
  if (location === 'network') return 'Réseau';
  if ('node' in location) return `Nœud ${location.node}`;
  if ('station' in location) return `Station ${location.station}`;
  if ('station_limit' in location) {
    const limit = location.station_limit;
    return [`Station ${limit.station}`, limit.configuration_id, limit.subject, limit.equation].filter(Boolean).join(' · ');
  }
  if ('element_inlet' in location) return `Entrée de ${location.element_inlet}`;
  return `Conduite ${location.pipe_point.pipe_id}, point ${location.pipe_point.point_index}`;
}

export function coverageLabel({ complete, partial, missing }: Coverage): string {
  const count = complete + partial + missing;
  if (complete === 0 && partial === 0) return `Indisponible · 0/${count}`;
  if (partial || missing) return `Partielle · ${complete}/${count} complets, ${partial} partiel${partial > 1 ? 's' : ''}`;
  return `Complète · ${complete}/${count}`;
}

export function runStatus(status: string): string {
  switch (status) {
    case 'converged': return 'Terminée';
    case 'not_converged': return 'Interrompue · non convergée';
    case 'ill_posed': return 'Interrompue · problème mal posé';
    case 'running': return 'En cours';
    case 'stream_interrupted': return 'Flux interrompu';
    default: return status;
  }
}

export function comparisonNodes(a: ComparisonRun, b: ComparisonRun): string[] {
  function nodes(run: ComparisonRun): Set<string> {
    const ids = new Set<string>();
    for (const step of run.steps) {
      for (const node of Object.keys(step.pressure_pa_abs)) ids.add(node);
    }
    return ids;
  }
  const left = nodes(a);
  const right = nodes(b);
  return [...left].filter(node => right.has(node)).sort();
}

type Point = { time: number; value: number | null };

export function pressurePoints(steps: readonly TransientStep[], node: string): Point[] {
  return steps.map(step => ({ time: step.time_s, value: step.pressure_pa_abs[node] ?? null }));
}

export type AlignedPressure = {
  time: number;
  reference: number | null;
  variant: number | null;
  difference: number | null;
};

export function alignPressure(reference: readonly Point[], variant: readonly Point[]): AlignedPressure[] {
  const a = new Map(reference.map(point => [point.time, point.value]));
  const b = new Map(variant.map(point => [point.time, point.value]));
  return [...new Set([...a.keys(), ...b.keys()])].sort((x, y) => x - y).map(time => {
    const reference = a.get(time) ?? null;
    const variant = b.get(time) ?? null;
    return { time, reference, variant, difference: reference == null || variant == null ? null : variant - reference };
  });
}

export function maxPressureDifference(rows: readonly AlignedPressure[]): AlignedPressure | undefined {
  let worst: AlignedPressure | undefined;
  for (const row of rows) {
    if (row.difference == null) continue;
    if (worst?.difference == null || Math.abs(row.difference) > Math.abs(worst.difference)) worst = row;
  }
  return worst;
}

export function pressureComparisonReport(node: string | undefined, rows: readonly AlignedPressure[]) {
  if (!node) return null;
  const maximum = maxPressureDifference(rows);
  return {
    node_id: node,
    common_instant_count: rows.filter(row => row.difference != null).length,
    maximum_difference: maximum?.difference != null ? {
      time_s: maximum.time,
      reference_pa_abs: maximum.reference,
      variant_pa_abs: maximum.variant,
      variant_minus_reference_pa: maximum.difference,
      absolute_difference_pa: Math.abs(maximum.difference),
    } : null,
  };
}

type PressureMargin = {
  value: number;
  time: number;
  node: string;
  kind: 'min' | 'max';
  boundary: number;
};

export function publishedPressureMargin(run: ComparisonRun): PressureMargin | undefined {
  let smallest: PressureMargin | undefined;
  for (const node of run.limits ?? []) {
    const bounds = node.pressure_bounds_pa_abs;
    if (!bounds) continue;
    for (const step of run.steps) {
      const pressure = step.pressure_pa_abs[node.id];
      if (pressure == null) continue;
      for (const kind of ['min', 'max'] as const) {
        const boundary = bounds[kind];
        if (boundary == null) continue;
        const value = kind === 'min' ? pressure - boundary : boundary - pressure;
        if (!smallest || value < smallest.value || (value === smallest.value && (
          step.time_s < smallest.time || (step.time_s === smallest.time && node.id < smallest.node)
        ))) {
          smallest = { value, time: step.time_s, node: node.id, kind, boundary };
        }
      }
    }
  }
  return smallest;
}

type StationMargin = NonNullable<TransientStep['compressor_stations']>[string]['margins'][number];
export type PublishedStationMargin = StationMargin & { key: string; station: string; time: number };

export function publishedStationMargins(run: ComparisonRun): PublishedStationMargin[] {
  const minimum = new Map<string, PublishedStationMargin>();
  for (const step of run.steps) {
    for (const [station, report] of Object.entries(step.compressor_stations ?? {})) {
      for (const margin of report.margins ?? []) {
        const key = JSON.stringify([station, margin.equation, margin.subject, margin.unit]);
        const old = minimum.get(key);
        if (!old || margin.value_si < old.value_si) {
          minimum.set(key, { ...margin, station, time: step.time_s, key });
        }
      }
    }
  }
  return [...minimum.values()];
}

export function verifiedLimits(run: ComparisonRun, document: NetworkDocument): ComparisonRun {
  if (document.network_sha256 !== run.networkHash) return run;
  return { ...run, network: document.network, limits: document.network.nodes };
}

export function nodalExtremaDifference(reference: ComparisonRun, variant: ComparisonRun) {
  const a = reference.summary;
  const b = variant.summary;
  if (reference.networkHash !== variant.networkHash || !a || !b
      || reference.status !== 'converged' || variant.status !== 'converged'
      || a.requested_end_s !== b.requested_end_s
      || a.last_accepted_time_s !== a.requested_end_s || b.last_accepted_time_s !== b.requested_end_s) return undefined;
  const left = a.accepted.node_pressure_pa_abs;
  const right = b.accepted.node_pressure_pa_abs;
  if (left.coverage.complete !== a.accepted_steps || right.coverage.complete !== b.accepted_steps
      || !left.min || !left.max || !right.min || !right.max) return undefined;
  return { min: right.min.value - left.min.value, max: right.max.value - left.max.value };
}

// An older archive may lack this diagnostic. Never infer a clean run from missing observations.
export function checkedPressureLimits(summary?: BalanceSummary | null) {
  const limits = summary?.node_pressure_limits;
  if (!summary || !limits?.coverage) return;
  const { minimum, first_violation: first, violated_steps: violations, node_count: total, bounded_nodes: bounded } = limits;
  const { complete, partial, missing } = limits.coverage;
  const observed = complete + partial;
  if (![total, bounded, complete, partial, missing, violations, summary.accepted_steps]
    .every(value => Number.isSafeInteger(value) && value >= 0)
    || bounded > total || observed + missing !== summary.accepted_steps || violations > observed
    || (observed && !bounded) || (partial && bounded < 2)) return;
  if (!observed) return minimum === null && first === null ? limits : undefined;
  for (const point of [minimum, first]) {
    if (!point) continue;
    const { pressure_pa_abs: p, boundary_pa_abs: bound, margin_pa: margin, time_s: time } = point;
    if (typeof point.node !== 'string' || !point.node.trim() || !['min', 'max'].includes(point.bound)
      || ![p, bound, margin, time, summary.last_accepted_time_s, summary.initial_time_s].every(Number.isFinite)
      || summary.last_accepted_time_s == null || time <= summary.initial_time_s || time > summary.last_accepted_time_s
      || Math.abs(margin - (point.bound === 'min' ? p - bound : bound - p))
        > 4 * Number.EPSILON * Math.max(Math.abs(p), Math.abs(bound))) return;
  }
  if (!minimum || (minimum.margin_pa < 0) !== (violations > 0)) return;
  if (violations === 0) return first === null ? limits : undefined;
  if (first && first.margin_pa < 0 && first.margin_pa >= minimum.margin_pa && first.time_s <= minimum.time_s) return limits;
}

export function missedStockMinimum(run: ComparisonRun) {
  const stock = run.summary?.accepted.linepack_kg;
  const min = stock?.min;
  if (!min || !Number.isFinite(min.value) || !Number.isFinite(min.time_s)
    || stock.coverage.partial || stock.coverage.missing || stock.coverage.complete !== run.summary?.accepted_steps) return;
  let published = Infinity;
  for (const step of run.steps) {
    if (!Number.isFinite(step.linepack_kg) || step.time_s === min.time_s) return;
    published = Math.min(published, step.linepack_kg);
  }
  if (Number.isFinite(published) && published > min.value) return { gap: published - min.value, time: min.time_s };
}
