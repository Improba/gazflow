import type { TransientRequest, TransientResponse, TransientStep } from '../services/apiV2';
import { canonicalJson } from './transportPlan';

type Report = Pick<TransientResponse, 'transport_cost' | 'status' | 'last_accepted_time_s'>;
type Ledger = Extract<NonNullable<Report['transport_cost']>, { status: 'allocated' }>['report'];
type Verdict = { reason: string } | { delta: number };

export type PlanEvidence = {
  request: TransientRequest;
  report: Report;
  steps: TransientStep[];
  history: { acceptedTimes: number[]; blockDigests: string[]; cutVerified: boolean };
  hasViolations: boolean;
};

const same = (a: unknown, b: unknown) => canonicalJson(a) === canonicalJson(b);
const close = (a: number, b: number) => Number.isFinite(a) && Number.isFinite(b)
  && Math.abs(a - b) <= 1e-8 * Math.max(1, Math.abs(a), Math.abs(b));
const smaller = (a: number, b: number) => a < b && !close(a, b);
const label = (reason: string) => ({ reason });

const validDigest = (value: string) => typeof value === 'string' && /^[a-f0-9]{64}$/.test(value);

type HistoryBlock = {
  times_s: number[];
  outputs: Pick<TransientStep, 'time_s'>[];
  checkpoint_sha256: string;
  output_prefix_sha256?: string[];
};

/** A partial block contributes only the accepted states through the cut, inclusive. */
export function includePlanBlock(history: PlanEvidence['history'], cut: number, block: HistoryBlock) {
  const end = block.times_s.at(-1);
  const prefixes = block.output_prefix_sha256;
  if (end === undefined || !validDigest(block.checkpoint_sha256)
    || (prefixes !== undefined && (!Array.isArray(prefixes) || prefixes.length !== block.outputs.length
      || !prefixes.every(validDigest)
      || (block.outputs.at(-1)?.time_s === end && prefixes.at(-1) !== block.checkpoint_sha256)))) {
    throw new Error('Empreintes du bloc de calcul incohérentes.');
  }
  if (end <= cut) {
    history.blockDigests.push(block.checkpoint_sha256);
    if (end === cut) history.cutVerified = true;
  } else if (block.times_s[0] <= cut) {
    const index = block.outputs.findIndex(step => step.time_s === cut);
    if (index >= 0 && prefixes) {
      history.blockDigests.push(prefixes[index]);
      history.cutVerified = true;
    }
  }
}

export function comparePlanHistory(cut: number, first?: PlanEvidence, second?: PlanEvidence) {
  if (!first || !second) return 'unavailable';
  if (cut === 0) return 'no-past';
  const a = first.steps.filter(step => step.time_s <= cut);
  const b = second.steps.filter(step => step.time_s <= cut);
  if (!first.history.cutVerified || !second.history.cutVerified
    || a.at(-1)?.time_s !== cut || b.at(-1)?.time_s !== cut
    || first.history.acceptedTimes.at(-1) !== cut || second.history.acceptedTimes.at(-1) !== cut) return 'unavailable';
  return same(first.history, second.history) && same(a, b) ? 'matching' : 'different';
}

function chargesAndTariffs(inputs: Ledger['inputs']) {
  const { electricity_energy_j, operating_cost_eur, loss_nodes, ...tariffs } = inputs;
  return { electricity_energy_j, operating_cost_eur, tariffs: { ...tariffs, loss_nodes: [...loss_nodes].sort() } };
}

function equivalentCost(input: TransientRequest['transport_cost'], result: Ledger['inputs']) {
  return input != null && same(chargesAndTariffs(input), chargesAndTariffs(result));
}

function qualityIssue(item: PlanEvidence): string | undefined {
  const audit = item.steps.at(-1)?.quality?.delivery_audit_cumulative;
  const configured = item.request.delivery_audit;
  if (!configured || !('injection_nodes' in configured)) return 'Périmètre d’audit indisponible';
  for (const [sites, observations] of [
    [configured.delivery_nodes, Object.fromEntries(Object.entries(audit?.deliveries ?? {}).map(
      ([id, delivery]) => [id, delivery.hydrogen],
    ))],
    [configured.mixing_nodes, audit?.mixing ?? {}],
  ] as const) {
    for (const [id, limits] of Object.entries(sites ?? {})) {
      if (limits.minimum_hydrogen_mole_fraction == null && limits.maximum_hydrogen_mole_fraction == null) continue;
      const observed = observations[id];
      if (!observed || !Number.isFinite(observed.hydrogen_below_minimum_s)
        || !Number.isFinite(observed.hydrogen_above_maximum_s)) return `Qualité non observée pour ${id}`;
      if (observed.hydrogen_below_minimum_s > 0 || observed.hydrogen_above_maximum_s > 0) return `Limite de qualité dépassée pour ${id}`;
    }
  }
}

function withdrawalProfile(request: TransientRequest, id: string) {
  const series = request.boundary_profiles.mass_injection_kg_s?.[id];
  if (series) return series.interpolation === 'step' && series.points[0]?.time_s === 0 ? series.points : undefined;
  const rate = request.initial.conditions?.mass_injection_kg_s?.[id];
  return rate == null ? undefined : [{ time_s: 0, value: rate }];
}

function nominationIssue(first: TransientRequest, second: TransientRequest, clients: string[]): string | undefined {
  for (const id of clients) {
    const a = withdrawalProfile(first, id);
    const b = withdrawalProfile(second, id);
    if (!a || !b) return `Soutirage de ${id} non fixé en débit massique`;
    const changes = [...new Set([...a, ...b].map(point => point.time_s))].sort((x, y) => x - y);
    for (const time of changes) {
      const previous = Math.min(0, a.findLast(point => point.time_s <= time)!.value);
      const next = Math.min(0, b.findLast(point => point.time_s <= time)!.value);
      if (!close(previous, next)) return `Soutirage programmé différent pour ${id} à ${time} s`;
    }
  }
}

function auditIntervals(first: PlanEvidence, second: PlanEvidence, base: Ledger, next: Ledger): string | undefined {
  const clients = Object.keys(base.deliveries);
  if (clients.length === 0 || !same(clients.slice().sort(), Object.keys(next.deliveries).sort())) return 'Clients livrés différents';
  const configured = first.request.delivery_audit;
  if (!configured || !('injection_nodes' in configured)
    || clients.some(id => !Object.hasOwn(configured.delivery_nodes ?? {}, id))) return 'Clients hors du périmètre d’audit';
  const planned = nominationIssue(first.request, second.request, clients);
  if (planned) return planned;
  const times = [...(first.request.output_times_s ?? []), first.request.duration_s];
  if (!same(first.request.output_times_s, second.request.output_times_s)) return 'Grilles de comparaison différentes';
  const reports = [first, second].map(item => new Map(item.steps.map(step => [step.time_s, step.quality?.delivery_audit_cumulative])));
  const previous = new Map<string, { mass: number[]; energy: number[] }>();
  for (const time of times) {
    const [a, b] = reports.map(table => table.get(time));
    if (!a || !b || !close(a.duration_s, time) || !close(b.duration_s, time)
      || !same(a.basis, base.basis) || !same(b.basis, next.basis)) return `Livraisons non observées à ${time} s`;
    for (const id of clients) {
      const earlier = previous.get(id) ?? { mass: [0, 0], energy: [0, 0] };
      // An audited site only acquires a cumulative row after its first withdrawal.
      const mass = [a.deliveries[id]?.mass_kg ?? 0, b.deliveries[id]?.mass_kg ?? 0];
      const energy = [a.deliveries[id]?.gross_energy_j ?? 0, b.deliveries[id]?.gross_energy_j ?? 0];
      if (mass.some((value, i) => smaller(value, earlier.mass[i]))
        || energy.some((value, i) => smaller(value, earlier.energy[i]))) return `Cumul de livraison incohérent pour ${id}`;
      if (!close(mass[0] - earlier.mass[0], mass[1] - earlier.mass[1])
        || !close(energy[0] - earlier.energy[0], energy[1] - earlier.energy[1])) return `Service différent pour ${id} à ${time} s`;
      previous.set(id, { mass, energy });
    }
  }
  for (const id of clients) {
    const final = previous.get(id)!;
    if (!close(base.deliveries[id].mass_kg, final.mass[0]) || !close(next.deliveries[id].mass_kg, final.mass[1])
      || !close(base.deliveries[id].gross_energy_j, final.energy[0]) || !close(next.deliveries[id].gross_energy_j, final.energy[1])) {
      return `Audit des livraisons de clôture incohérent pour ${id}`;
    }
  }
}

function stockEnergyIssue(first: PlanEvidence, second: PlanEvidence): string | undefined {
  const [a, b] = [first, second].map(item => item.steps.at(-1)?.quality?.delivery_audit_cumulative?.gross_energy_balance);
  if (!a || !b || [a.initial_j, a.final_j, b.initial_j, b.final_j].some(value => !Number.isFinite(value) || value < 0)) {
    return 'Énergie PCS du stock indisponible';
  }
  if (!close(a.initial_j, b.initial_j)) return 'Énergies PCS des stocks de départ différentes';
  if (!close(a.final_j, b.final_j)) return 'Énergies PCS des stocks de clôture différentes';
  if (smaller(a.final_j, a.initial_j) || smaller(b.final_j, b.initial_j)) {
    return 'Énergie PCS du stock de clôture inférieure à celle du départ';
  }
}

export function comparePlanCost(cut: number, first?: PlanEvidence, second?: PlanEvidence): Verdict {
  if (!first || !second) return label('Rejeux correspondants à vérifier');
  const a = first.report.transport_cost;
  const b = second.report.transport_cost;
  if (a?.status !== 'allocated') return label('Référence sans coût C09 alloué');
  if (b?.status !== 'allocated') return label('Variante sans coût C09 alloué');
  const base = a.report;
  const next = b.report;
  const duration = first.request.duration_s;
  if (second.request.duration_s !== duration || !close(base.duration_s, duration) || !close(next.duration_s, duration)
    || [first, second].some(item => item.report.status !== 'converged' || item.report.last_accepted_time_s !== duration
      || item.steps.at(-1)?.time_s !== duration)) return label('Horizon ou restitution incomplets');
  const past = comparePlanHistory(cut, first, second);
  if (past === 'unavailable') return label('Passé simulé indisponible à la coupure');
  if (past === 'different') return label('Passé simulé différent');
  if (first.hasViolations || second.hasViolations) return label('Contrainte violée ou non résolue');
  if (!equivalentCost(first.request.transport_cost, base.inputs) || !equivalentCost(second.request.transport_cost, next.inputs)) {
    return label('Tarifs ou charges différents de la requête');
  }
  const initialCharges = chargesAndTariffs(base.inputs);
  const candidateCharges = chargesAndTariffs(next.inputs);
  if (!same(initialCharges.tariffs, candidateCharges.tariffs) || !same(first.request.delivery_audit, second.request.delivery_audit)) {
    return label('Tarifs ou périmètre d’audit différents');
  }
  if (!same(base.basis, next.basis)) return label('Bases de livraison différentes');
  if (!close(base.opening_stock.mass_kg, next.opening_stock.mass_kg)) return label('Stocks de départ différents');
  if (!close(base.closing_stock.mass_kg, first.steps.at(-1)!.linepack_kg)
    || !close(next.closing_stock.mass_kg, second.steps.at(-1)!.linepack_kg)) return label('Stock C09 différent du stock hydraulique publié');
  if (!close(base.closing_stock.mass_kg, next.closing_stock.mass_kg)) return label('Stocks de clôture différents');
  if (smaller(base.closing_stock.mass_kg, base.opening_stock.mass_kg)
    || smaller(next.closing_stock.mass_kg, next.opening_stock.mass_kg)) return label('Stock de clôture inférieur au stock de départ');
  const intervalIssue = auditIntervals(first, second, base, next);
  if (intervalIssue) return label(intervalIssue);
  const inventoryIssue = stockEnergyIssue(first, second);
  if (inventoryIssue) return label(inventoryIssue);
  const observedQualityIssue = qualityIssue(first) ?? qualityIssue(second);
  if (observedQualityIssue) return label(observedQualityIssue);
  if (smaller(next.total_allocated_eur, base.total_allocated_eur)) {
    const worseClient = Object.keys(base.deliveries)
      .find(id => smaller(base.deliveries[id].total_eur, next.deliveries[id].total_eur));
    if (worseClient) return label(`Coût alloué en hausse pour ${worseClient}`);
    if (cut > 0 && (smaller(candidateCharges.electricity_energy_j, initialCharges.electricity_energy_j)
      || smaller(candidateCharges.operating_cost_eur, initialCharges.operating_cost_eur))) {
      return label('Baisse de charges déclarées sans ventilation à la coupure');
    }
  }
  const delta = next.total_allocated_eur - base.total_allocated_eur;
  if (!Number.isFinite(delta)) return label('Écart hors domaine numérique');
  return { delta: close(next.total_allocated_eur, base.total_allocated_eur) ? 0 : delta };
}
