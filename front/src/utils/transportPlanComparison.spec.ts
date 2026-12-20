import { describe, expect, it } from 'vitest';
import type { TransientRequest, TransientResponse, TransientStep } from '../services/apiV2';
import { comparePlanCost, comparePlanHistory, includePlanBlock, type PlanEvidence } from './transportPlanComparison';

const cut = 60;
const hours = [60, 120, 180];
const customers = ['nord', 'sud'];
const cost: NonNullable<TransientRequest['transport_cost']> = {
  rule: 'source_mass_v1', opening_stock_eur_per_kg: .4, purchase_eur_per_kg: { source: .5 },
  loss_nodes: [], electricity_energy_j: 0, electricity_eur_per_mwh: 75, operating_cost_eur: 20,
};
const auditInput: NonNullable<TransientRequest['delivery_audit']> = {
  injection_nodes: ['source'], delivery_nodes: { nord: {}, sud: {} },
};
const basis = { combustion_temperature: 'c0', metering_temperature: 'c15', metering_pressure_pa_abs: 101325 } as const;
function step(time_s: number, mass: number, cumulative: [number, number]): TransientStep {
  const origin = { initial_stock_kg: mass, source_kg: {} };
  const deliveries = Object.fromEntries(customers.map((id, i) => [id, {
    mass_kg: cumulative[i], gross_energy_j: cumulative[i] * 5e7,
    component_moles: [], gross_calorific_value_j_kg: 5e7, reference_volume_m3: null,
    gross_wobbe_j_m3: null, origin_mass_kg: origin,
    hydrogen: { limits: {}, flowing_seconds: time_s, minimum_hydrogen_mole_fraction: 0,
      maximum_hydrogen_mole_fraction: 0, hydrogen_below_minimum_s: 0, hydrogen_above_maximum_s: 0 },
  }]));
  return {
    time_s, linepack_kg: mass, pressure_pa_abs: { nord: 3e6 }, inlet_mass_flow_kg_s: {},
    outlet_mass_flow_kg_s: {}, inlet_normal_flow_m3_s: {}, outlet_normal_flow_m3_s: {},
    quality: { node_properties: {}, delivery_audit_cumulative: { duration_s: time_s, basis, deliveries, mixing: {},
      source_mass_balance: { initial: origin, final_stock: origin, injected: origin, withdrawn: origin, fuel: origin, max_absolute_residual_kg: 0 },
      gross_energy_balance: { initial_j: 5e9, final_j: mass * 5e7, injected_j: 0, withdrawn_j: 0, fuel_j: 0 },
    } },
  };
}

function evidence(total = 150): PlanEvidence {
  const opening = { mass_kg: 100, gas_eur: 40 };
  const closing = { mass_kg: 100, gas_eur: 40, shared_eur: 20, total_eur: 60 };
  const delivery = { mass_kg: 30, gross_energy_j: 30 * 5e7, gas_eur: 15, shared_eur: 20,
    total_eur: (total - closing.total_eur) / 2, total_eur_per_mwh_gross: 108 };
  const steps = [step(60, 100, [10, 10]), step(120, 100, [20, 20]), step(180, 100, [30, 30])];
  const report: PlanEvidence['report'] = {
    status: 'converged', last_accepted_time_s: 180,
    transport_cost: { status: 'allocated', report: {
      inputs: { ...cost }, duration_s: 180, basis, opening_stock: opening, closing_stock: closing,
      purchases: { mass_kg: 60, gas_eur: 30 }, fuel: { mass_kg: 0, gas_eur: 0 }, losses: {},
      electricity_eur: 0, shared_cost_eur: 20, allocation_mass_kg: 160, total_input_eur: total,
      total_allocated_eur: total, signed_residual_eur: 0, deliveries: { nord: { ...delivery }, sud: { ...delivery } },
    } },
  };
  return {
    request: { network_id: 'plan-net', delivery: 'batch', duration_s: 180, output_times_s: hours.slice(0, -1), delivery_audit: auditInput,
      transport_cost: { ...cost }, initial: { method: 'steady', conditions: { pressure_pa_abs: { source: 3e6 },
        mass_injection_kg_s: { nord: -1 / 6, sud: -1 / 6 } } }, boundary_profiles: {} },
    report, steps, history: { acceptedTimes: [30, 60], cutVerified: true, blockDigests: ['a'.repeat(64)] }, hasViolations: false,
  };
}
function ledger(item: PlanEvidence) {
  return (item.report.transport_cost as Extract<NonNullable<TransientResponse['transport_cost']>, { status: 'allocated' }>).report;
}

describe('comparaison R11 du plan J/J+1', () => {
  it('n’affiche un écart que pour une économie à service, historique et stock comparables', () => {
    expect(comparePlanCost(cut, evidence(), evidence(135))).toEqual({ delta: -15 });
    expect(comparePlanCost(cut, evidence(), undefined)).toHaveProperty('reason');
    const interrupted = evidence(100);
    interrupted.report.status = 'not_converged';
    expect(comparePlanCost(cut, evidence(), interrupted)).toHaveProperty('reason');
  });

  it('distingue le passé relu, son altération et une coupure absente', () => {
    const reference = evidence();
    const changed = evidence(100);
    changed.steps[0] = { ...changed.steps[0], pressure_pa_abs: { nord: 2.9e6 } };
    expect(comparePlanHistory(cut, reference, changed)).toBe('different');
    changed.steps = reference.steps;
    changed.history.blockDigests[0] = 'b'.repeat(64);
    expect(comparePlanHistory(cut, reference, changed)).toBe('different');
    changed.history.blockDigests = reference.history.blockDigests;
    changed.history.acceptedTimes = [29, 60];
    expect(comparePlanHistory(cut, reference, changed)).toBe('different');
    expect(comparePlanHistory(cut, reference, { ...changed, steps: changed.steps.slice(1) })).toBe('unavailable');
    expect(comparePlanCost(cut, reference, changed)).toHaveProperty('reason', 'Passé simulé différent');
  });

  function spanning(prefix: string | undefined, end = 'e'.repeat(64)) {
    const plan = evidence();
    plan.history = { acceptedTimes: [30, 60], blockDigests: [], cutVerified: false };
    includePlanBlock(plan.history, cut, {
      times_s: [30, 60, 90, 120], outputs: [{ time_s: 60 }, { time_s: 120 }],
      checkpoint_sha256: end, output_prefix_sha256: prefix === undefined ? undefined : [prefix, end],
    });
    return plan;
  }

  it('compare les états non publiés avant la coupure et ignore le futur dans le même bloc', () => {
    const reference = spanning('b'.repeat(64));
    const future = spanning('b'.repeat(64), 'c'.repeat(64));
    const past = spanning('a'.repeat(64));
    expect(comparePlanHistory(cut, reference, future)).toBe('matching');
    expect(comparePlanHistory(cut, reference, past)).toBe('different');
    expect(comparePlanCost(cut, reference, past)).toHaveProperty('reason', 'Passé simulé différent');
  });

  it('conserve les blocs historiques complets et ne chiffre pas un passé incomplet', () => {
    const old = spanning(undefined);
    expect(comparePlanHistory(cut, old, old)).toBe('unavailable');
    expect(comparePlanCost(cut, evidence(), old)).toHaveProperty('reason', 'Passé simulé indisponible à la coupure');
    expect(comparePlanHistory(0, old, old)).toBe('no-past');
    includePlanBlock(old.history, cut, {
      times_s: [30, 60], outputs: [{ time_s: 60 }], checkpoint_sha256: 'a'.repeat(64),
    });
    expect(comparePlanHistory(cut, old, evidence())).toBe('matching');
  });

  it('refuse un index tronqué, une empreinte invalide ou un dernier état incohérent', () => {
    for (const prefixes of [[], ['x'], ['d'.repeat(64)]]) {
      expect(() => includePlanBlock(evidence().history, cut, {
        times_s: [30, 60], outputs: [{ time_s: 60 }], checkpoint_sha256: 'a'.repeat(64),
        output_prefix_sha256: prefixes,
      })).toThrow(/Empreintes/);
    }
  });

  it('refuse la vidange du stock même si les deux variantes terminent au même niveau', () => {
    const reference = evidence();
    const variant = evidence(100);
    ledger(reference).closing_stock.mass_kg = 95;
    ledger(variant).closing_stock.mass_kg = 95;
    for (const item of [reference, variant]) item.steps[2] = { ...item.steps[2], linepack_kg: 95 };
    expect(comparePlanCost(cut, reference, variant)).toHaveProperty('reason', 'Stock de clôture inférieur au stock de départ');
    ledger(reference).closing_stock.mass_kg = 100;
    reference.steps[2].linepack_kg = 100;
    expect(comparePlanCost(cut, reference, variant)).toHaveProperty('reason', 'Stocks de clôture différents');
  });

  it('refuse une économie par appauvrissement du stock à masse et livraisons identiques', () => {
    const reference = evidence();
    const variant = evidence(135);
    const a = reference.steps[2].quality!.delivery_audit_cumulative!.gross_energy_balance;
    const b = variant.steps[2].quality!.delivery_audit_cumulative!.gross_energy_balance;
    b.final_j = 4.9e9;
    expect(comparePlanCost(cut, reference, variant)).toEqual({ reason: 'Énergies PCS des stocks de clôture différentes' });
    a.final_j = b.final_j;
    expect(comparePlanCost(cut, reference, variant)).toEqual({ reason: 'Énergie PCS du stock de clôture inférieure à celle du départ' });
    b.initial_j = Number.NaN;
    expect(comparePlanCost(cut, reference, variant)).toEqual({ reason: 'Énergie PCS du stock indisponible' });
    b.initial_j = 5.1e9;
    expect(comparePlanCost(cut, reference, variant)).toEqual({ reason: 'Énergies PCS des stocks de départ différentes' });
  });

  it('conserve les coûts individuels et refuse un écart sans bilan énergétique publié', () => {
    const variant = evidence(135);
    const audit = variant.steps[2].quality!.delivery_audit_cumulative!;
    Reflect.deleteProperty(audit, 'gross_energy_balance');
    expect(comparePlanCost(cut, evidence(), variant)).toEqual({ reason: 'Énergie PCS du stock indisponible' });
    expect(ledger(variant).total_allocated_eur).toBe(135);
  });

  it('rejette un report de livraison à service global et bilan final identiques', () => {
    const variant = evidence(100);
    variant.steps[1] = step(120, 100, [18, 22]);
    expect(comparePlanCost(cut, evidence(), variant)).toHaveProperty('reason', 'Service différent pour nord à 120 s');
    variant.steps[1] = { ...variant.steps[1], quality: undefined };
    expect(comparePlanCost(cut, evidence(), variant)).toHaveProperty('reason', 'Livraisons non observées à 120 s');
  });

  it('admet un client audité dont le premier retrait est postérieur à la coupure', () => {
    const reference = evidence();
    const variant = evidence(135);
    for (const item of [reference, variant]) {
      delete item.steps[0].quality!.delivery_audit_cumulative!.deliveries.nord;
      item.request.boundary_profiles = { mass_injection_kg_s: { nord: { interpolation: 'step',
        points: [{ time_s: 0, value: 0 }, { time_s: 60, value: -.25 }] } } };
    }
    expect(comparePlanCost(cut, reference, variant)).toEqual({ delta: -15 });
  });

  it('refuse une baisse du service prescrit compensée entre deux sorties communes', () => {
    const variant = evidence(120);
    variant.request.boundary_profiles = { mass_injection_kg_s: { nord: { interpolation: 'step', points: [
      { time_s: 0, value: -1 / 6 }, { time_s: 75, value: -1 / 12 }, { time_s: 90, value: -1 / 4 },
      { time_s: 105, value: -1 / 6 },
    ] } } };
    expect(comparePlanCost(cut, evidence(), variant)).toHaveProperty('reason', 'Soutirage programmé différent pour nord à 75 s');
  });

  it('refuse une économie qui augmente la facture allouée à un client ou retranche des charges au passé', () => {
    const variant = evidence(135);
    ledger(variant).deliveries.nord.total_eur = 50;
    expect(comparePlanCost(cut, evidence(), variant)).toHaveProperty('reason', 'Coût alloué en hausse pour nord');
    ledger(variant).deliveries.nord.total_eur = 38;
    ledger(variant).inputs.operating_cost_eur = 15;
    variant.request.transport_cost = { ...cost, operating_cost_eur: 15 };
    expect(comparePlanCost(cut, evidence(), variant)).toHaveProperty('reason', 'Baisse de charges déclarées sans ventilation à la coupure');
  });

  it('exige un coût correspondant aux hypothèses soumises et signale les contraintes observées', () => {
    const variant = evidence(100);
    ledger(variant).inputs.electricity_eur_per_mwh = 40;
    expect(comparePlanCost(cut, evidence(), variant)).toHaveProperty('reason', 'Tarifs ou charges différents de la requête');
    ledger(variant).inputs.electricity_eur_per_mwh = 75;
    variant.hasViolations = true;
    expect(comparePlanCost(cut, evidence(), variant)).toHaveProperty('reason', 'Contrainte violée ou non résolue');
  });
});
