import { describe, expect, it } from 'vitest';
import type { NetworkDocument, TransientResponse, TransientStep } from '../services/apiV2';
import { planOutcome, planRequest, readCostFile, readForecast, readInitial, readNomination, restorePlanExecutions, twoGasDays, utcText, versionedPlanRequest,
  type ForecastFile, type InitialFile, type NominationFile, type Plan, type Variant } from './transportPlan';

const sha = 'a'.repeat(64);
const doc: NetworkDocument = {
  network_id: 'plan-net', network_sha256: sha,
  network: {
    nodes: [
      { id: 'a', kind: 'entry', elevation_m: 0 },
      { id: 'b', kind: 'exit', elevation_m: 0, mass_flow_bounds_kg_s: { min: -2, max: 0 } },
      { id: 'branch', kind: 'interior', elevation_m: 0 },
    ],
    edges: [
      { kind: 'pipe', id: 'tube', from: 'a', to: 'b', length_m: 1000, diameter_m: .5, roughness_m: .00001 },
      { kind: 'pipe', id: 'branch-tube', from: 'a', to: 'branch', length_m: 20, diameter_m: .05, roughness_m: .00001 },
      { kind: 'valve', id: 'gate', from: 'a', to: 'branch' },
      { kind: 'compressor_station', id: 's1', from: 'a', to: 'branch', mass_flow_bounds_kg_s: { min: 0, max: 10 },
        limits: { outlet_max_pressure_pa_abs: 5.5e6 } },
    ],
  },
};
function nominal(id: string, from: number, until: number, rates: [number, number][]): NominationFile {
  return {
    schema_version: 'gazflow-plan-nomination/v1', id, source: `Hypothèse indépendante ${id}`,
    from_utc: utcText(from), until_utc: utcText(until),
    mass_profiles_kg_s: { b: rates.map(([time_s, value]) => ({ time_s, value })) },
  };
}
function planning(): Plan {
  const day = { date: '2025-10-25', cutoff: '06:00', zone: 'Europe/Paris' };
  const time = twoGasDays(day);
  const p = 5e6;
  const initial: InitialFile = {
    schema_version: 'gazflow-plan-initial/v1', network_sha256: sha,
    time_utc: utcText(time.start), source: 'État uniforme indépendant sans écoulement',
    initial: {
      method: 'supplied', pressure_pa_abs: { a: p, b: p, branch: p },
      pipe_profiles: Object.fromEntries([['tube', 1000], ['branch-tube', 20]].map(([id, length]) => [String(id), [
        { position_m: 0, pressure_pa_abs: p, mass_flow_kg_s: 0 },
        { position_m: Number(length), pressure_pa_abs: p, mass_flow_kg_s: 0 },
      ]])),
      conditions: { pressure_pa_abs: { a: p }, mass_injection_kg_s: { b: 0 } },
    }, model: { preset: 'g20_nominal' },
  };
  return {
    schema_version: 'gazflow-transport-plan/v1', network_id: doc.network_id, network_sha256: sha, day, cut_s: time.day1,
    initial, nominations: [nominal('J-v1', time.start, time.boundary, [[0, 0], [300, -1]]),
      nominal('J1-v1', time.boundary, time.end, [[0, -1], [3600, -.5]])],
    commands: [{ station: 's1', time_s: 600, control: { command: 'forced_bypass' } }],
    outages: [], variants: [],
  };
}

describe('plan J/J+1', () => {
  it('construit une seule requête sur deux journées physiques avec état daté complet', () => {
    const plan = planning();
    const request = planRequest(plan, doc);
    expect(twoGasDays(plan.day)).toMatchObject({ day1: 90_000, day2: 86_400, duration: 176_400 });
    expect(request.duration_s).toBe(176_400);
    expect(request.initial).toEqual(plan.initial.initial);
    expect(request.output_times_s).toContain(90_000);
    expect(request.calendar_origin).toMatchObject({ start_utc: '2025-10-25T04:00:00Z' });
    expect(request.calendar_origin?.source).toContain('J-v1, J1-v1');
    expect(twoGasDays({ ...plan.day, date: '2025-03-29' })).toMatchObject({ day1: 82_800, day2: 86_400 });
  });

  it('conserve à l’identique les consignes et commandes avant la coupure', () => {
    const plan = planning();
    const t = twoGasDays(plan.day);
    const variant: Variant = {
      id: 'renom', label: 'Renomination après gel', source: 'Nouvelle demande déclarée par la centrale',
      nomination: nominal('J1-v2', t.boundary, t.boundary + 5400, [[0, -.2], [1800, -.8]]),
      outages: [{ element: 'gate', from_s: t.day1 + 7200, until_s: t.day1 + 10800 }],
      commands: [{ time_s: t.day1 + 1, station: 's1', control: { command: 'simplified',
        configuration_id: 'manuel', model: { kind: 'free' }, setpoint: { quantity: 'pressure_ratio', value: 1.05 } } }],
    };
    const base = planRequest(plan, doc);
    const result = planRequest(plan, doc, variant);
    expect(result.initial).toEqual(base.initial);
    expect(result.output_times_s).toEqual(base.output_times_s);
    const points = result.boundary_profiles.mass_injection_kg_s?.b.points ?? [];
    expect(points.filter(point => point.time_s < plan.cut_s))
      .toEqual(base.boundary_profiles.mass_injection_kg_s?.b.points.filter(point => point.time_s < plan.cut_s));
    expect(points.slice(2)).toEqual([
      { time_s: 90_000, value: -.2 }, { time_s: 91_800, value: -.8 }, { time_s: 95_400, value: -.5 },
    ]);
    expect(result.events?.filter(event => event.time_s < plan.cut_s)).toEqual(base.events);
    expect(result.events?.slice(1)).toMatchObject([
      { action: 'station', element_id: 's1', time_s: 90_001, control: { configuration_id: 'manuel' } },
      { action: 'close', element_id: 'gate', time_s: 97_200 },
      { action: 'open', element_id: 'gate', time_s: 100_800 },
    ]);
    expect(result.calendar_origin?.source).toContain('J-v1, J1-v1, J1-v2');
    expect(result.calendar_origin?.source).toContain(variant.source);
  });

  it('refuse état incomplet, autre réseau, fenêtre DST erronée, capacité dépassée et commande dans le passé', () => {
    const plan = planning();
    expect(() => planRequest(plan, { ...doc, network_sha256: 'b'.repeat(64) })).toThrow('révision');
    const incomplete = planning();
    if (incomplete.initial.initial.method === 'supplied') delete incomplete.initial.initial.pipe_profiles.tube;
    expect(() => planRequest(incomplete, doc)).toThrow('profil de chaque conduite');
    const wrongDay = planning();
    wrongDay.nominations[1].from_utc = '2025-10-26T04:00:00Z';
    expect(() => planRequest(wrongDay, doc)).toThrow('journée physique');
    const capacity = planning();
    capacity.nominations[1].mass_profiles_kg_s.b[0].value = -3;
    expect(() => planRequest(capacity, doc)).toThrow('Capacité massique');
    const branch: Variant = { id: 'x', label: 'Erreur', source: 'Reprise', commands: [], outages: [
      { element: 'gate', from_s: plan.cut_s - 1, until_s: plan.cut_s + 1 },
    ] };
    expect(() => planRequest(plan, doc, branch)).toThrow('futur modifiable');
    branch.outages = [];
    branch.commands.push({ station: 's1', time_s: plan.cut_s + 1, control: { command: 'simplified',
      configuration_id: 'x', model: { kind: 'free' }, setpoint: { quantity: 'outlet_pressure_pa_abs', value: 6e6 } } });
    expect(() => planRequest(plan, doc, branch)).toThrow('pression aval hors limite');
  });

  it('refuse une référence déclarée après le début du plan ou une renomination déclarée après la coupure', () => {
    const plan = planning();
    const time = twoGasDays(plan.day);
    plan.nominations[1].issued_at_utc = utcText(time.start + 1);
    expect(() => planRequest(plan, doc)).toThrow('émises au plus tard au début de J');
    plan.nominations[1].issued_at_utc = utcText(time.start);
    const nomination = { ...nominal('future', time.boundary, time.end, [[0, -1]]),
      issued_at_utc: utcText(time.boundary + 1) };
    expect(() => planRequest(plan, doc, { id: 'avenir', label: 'Avenir', source: 'Reçu après la coupure',
      nomination, commands: [], outages: [] })).toThrow('disponible à la coupure');
  });

  it('lie le résultat C10 au contenu du plan, y compris les débits antérieurs à la coupure', async () => {
    const plan = planning();
    const original = await versionedPlanRequest(plan, doc);
    expect(original.calendar_origin?.source).toMatch(/ · SHA-256 [a-f0-9]{64}$/);
    plan.nominations[0].mass_profiles_kg_s.b[1].value = -.75;
    const revised = await versionedPlanRequest(plan, doc);
    expect(revised.calendar_origin?.source).not.toEqual(original.calendar_origin?.source);
  });

  it('vérifie les formats UTC et publie le stock uniquement au terme effectivement atteint', () => {
    const plan = planning();
    expect(() => readInitial({ ...plan.initial, time_utc: '2025-02-29T04:00:00Z' })).toThrow('Instant UTC');
    expect(() => readNomination({ ...plan.nominations[0], mass_profiles_kg_s: { b: [{ time_s: 1, value: 1 }] } })).toThrow('commence à 0 s');
    const request = planRequest(plan, doc);
    const terminal = { status: 'converged', last_accepted_time_s: request.duration_s } as TransientResponse;
    const final: TransientStep = { time_s: request.duration_s, linepack_kg: 7200,
      pressure_pa_abs: {}, inlet_mass_flow_kg_s: {}, outlet_mass_flow_kg_s: {}, inlet_normal_flow_m3_s: {}, outlet_normal_flow_m3_s: {} };
    expect(planOutcome(terminal, [], request, ['station'])).toMatchObject({ finalStock: null, driveEnergyJ: null });
    expect(planOutcome(terminal, [final], request, [])).toMatchObject({
      finalStock: 7200, driveEnergyJ: 0, coveredSeconds: request.duration_s,
    });
    expect(planOutcome({ ...terminal, status: 'ill_posed' }, [final], request, [])).toMatchObject({ finalStock: null });
  });
});

function forecastPlan() {
  const plan = planning();
  const time = twoGasDays(plan.day);
  for (const nomination of plan.nominations) nomination.mass_profiles_kg_s = { branch: [{ time_s: 0, value: 0 }] };
  if (plan.initial.initial.conditions) plan.initial.initial.conditions.mass_injection_kg_s = { b: 0, branch: 0 };
  const forecast: ForecastFile = {
    schema_version: 'gazflow-plan-forecast/d03-v1', id: 'D03-automne', source: 'Prévision de recette',
    network_sha256: sha, issued_at_utc: utcText(time.start),
    nodes: { b: { series: 'distribution-idf', method: 'calendar_residual', allocation_fraction: .25, pcs_0c_mj_per_kg: 50,
      slots: Array.from({ length: 49 }, (_, hour) => ({
        start_utc: utcText(time.start + hour * 3600), prediction_mwh_pcs_0c: hour === 0 ? 0 : 100,
        last_input_receipt_utc: utcText(time.start - 3600),
      })) } },
  };
  plan.forecast = forecast;
  return { plan, forecast, time };
}

describe('prévisions D03', () => {
  it('convertit la part de PCS en débit et respecte la priorité des nominations sur J+1', () => {
    const { plan, time } = forecastPlan();
    plan.nominations[1].mass_profiles_kg_s.b = [{ time_s: 0, value: -.75 }];
    const request = planRequest(plan, doc);
    const points = request.boundary_profiles.mass_injection_kg_s?.b.points ?? [];
    expect(points).toHaveLength(26);
    expect(points[1]).toEqual({ time_s: 3600, value: -.5 });
    expect(points.at(-1)).toEqual({ time_s: time.day1, value: -.75 });
    expect(request.calendar_origin?.source).toContain('D03 D03-automne');
  });

  it('refuse les données futures, les trous du calendrier, les mauvais nœuds et un PCS absent', () => {
    const { plan, forecast, time } = forecastPlan();
    const profile = forecast.nodes.b;
    const future = structuredClone(forecast);
    future.nodes.b.slots[0].last_input_receipt_utc = utcText(time.start + 1);
    expect(() => readForecast(future)).toThrow('instant d’émission');
    expect(() => readForecast({ ...forecast, nodes: { b: { ...profile, pcs_0c_mj_per_kg: undefined } } })).toThrow('PCS');
    expect(() => planRequest({ ...plan, forecast: { ...forecast, network_sha256: 'b'.repeat(64) } }, doc)).toThrow('autre révision');
    expect(() => planRequest({ ...plan, forecast: { ...forecast, nodes: { a: profile } } }, doc)).toThrow('nœud de sortie');
    profile.slots.splice(25, 1);
    expect(() => planRequest(plan, doc)).toThrow('contigus');
    profile.slots.splice(25);
    expect(() => planRequest(plan, doc)).toThrow('couvrir exactement J et J+1');
  });
});

const costData = {
  schema_version: 'gazflow-plan-cost/v1',
  source: 'Hypothèses de recette',
  delivery_audit: { injection_nodes: ['a'], delivery_nodes: { b: {} } },
  transport_cost: {
    rule: 'source_mass_v1', opening_stock_eur_per_kg: .4, purchase_eur_per_kg: { a: .5 },
    loss_nodes: [], electricity_energy_j: 0, electricity_eur_per_mwh: 75, operating_cost_eur: 1.1,
  },
};

describe('valorisation C09', () => {
  it('refuse les prix ou charges manquants et conserve les états fournis sans coût', () => {
    const plan = planning();
    expect(planRequest(plan, doc)).not.toHaveProperty('transport_cost');
    plan.cost = readCostFile(costData);
    expect(() => planRequest(plan, doc)).toThrow('stationnaire');
    expect(() => readCostFile({ ...costData, transport_cost: { ...costData.transport_cost, purchase_eur_per_kg: {} } })).toThrow('prix d’achat');
    expect(() => readCostFile({ ...costData, transport_cost: { ...costData.transport_cost, electricity_energy_j: null } })).toThrow('Électricité');
  });

  it('refuse avant le calcul un soutirage nommé absent du périmètre C09', () => {
    const plan = planning();
    const { initial } = plan.initial;
    plan.initial.initial = { method: 'steady', conditions: { ...initial.conditions, pressure_pa_abs: { a: 5e6 } } };
    plan.initial.model = {
      model_options: { quality: true }, solver_options: {}, closure: { quality: {} },
    } as typeof plan.initial.model;
    const nodes = doc.network.nodes.map(node => node.id === 'branch' ? { ...node, kind: 'exit' as const } : node);
    const network = { ...doc, network: { ...doc.network, nodes } };
    plan.cost = readCostFile({ ...costData, delivery_audit: { injection_nodes: ['a'], delivery_nodes: { branch: {} } } });
    expect(() => planRequest(plan, network)).toThrow('retrait de b doit être suivi');
  });
});

function estimatedPlan() {
  const { plan, forecast, time } = forecastPlan();
  const decision = utcText(time.start + 60);
  const estimate = {
    decision_utc: decision, processed_utc: utcText(time.start), valid_through_utc: decision, pressure_age_ms: 0,
    confidence: 'eligible', d04_cycle_sha256: '4'.repeat(64), d07_journal_sha256: '7'.repeat(64),
    d07_replay_sha256: 'b'.repeat(64), observations_sha256: 'a'.repeat(64),
  } as const;
  plan.initial = { ...plan.initial, schema_version: 'gazflow-plan-initial/d08-v1', estimation: estimate };
  for (const nomination of plan.nominations) {
    nomination.issued_at_utc = utcText(time.start);
    nomination.mass_profiles_kg_s.b = [{ time_s: 0, value: 0 }];
  }
  return { plan, forecast, decision, estimate, time };
}

describe('ouverture d’un dossier de plan calculé', () => {
  it('reconstruit uniquement les références de relecture et écarte les résultats du fichier', async () => {
    const plan = planning();
    const variant: Variant = { id: 'alternative', label: '  Révision  ', source: 'Reprise', commands: [], outages: [] };
    plan.variants = [variant];
    const referenceRequest = await versionedPlanRequest(plan, doc);
    const variantRequest = await versionedPlanRequest(plan, doc, variant);
    const decisionRunId = 'transient-' + 'b'.repeat(32);
    const input_sha256 = 'c'.repeat(64);
    const [reference, restored] = await restorePlanExecutions(plan, [
      { id: 'reference', label: 'Titre du fichier', request: referenceRequest, decisionRunId: 'exécution invalide' },
      {
        id: 'variant', variantId: variant.id, request: variantRequest, input_sha256, decisionRunId,
        label: 'Numéro falsifié', state: 'completed', fromDossier: false, decisionVerified: true,
        report: { transport_cost: { status: 'allocated', report: { total_allocated_eur: -50 } } },
        outcome: { complete: true, finalStock: 9999 }, diagnostics: [null], evidence: {}, analysis: {}, error: 'ancien diagnostic',
      },
    ], doc);

    expect(reference).toMatchObject({ label: 'Référence', state: 'pending', fromDossier: true, decisionRunId: undefined });
    expect(restored).toEqual({
      id: 'variant', variantId: 'alternative', label: 'Révision', request: variantRequest, input_sha256, decisionRunId,
      state: 'pending', boundToPlan: true, fromDossier: true, decisionVerified: false,
    });
    expect(restored.request).not.toBe(variantRequest);
  });

  it('conserve la requête reconstruite d’un dossier C10 antérieur et refuse une requête altérée', async () => {
    const plan = planning();
    const request = planRequest(plan, doc);
    const [restored] = await restorePlanExecutions(plan, [{ id: 'ancien', request }], doc);
    expect(restored).toMatchObject({ request, boundToPlan: false, fromDossier: true, state: 'pending' });
    expect(restored.request).not.toBe(request);
    await expect(restorePlanExecutions(plan, [{
      id: 'ancien', request: { ...request, duration_s: request.duration_s + 1 },
    }], doc)).rejects.toThrow('diffère du plan gelé');
  });
});

describe('plan D08 depuis un état estimé', () => {
  it('R13 conserve la première prévision et refuse les deux contenus de la révision future', async () => {
    const { plan, forecast, time, estimate } = estimatedPlan();
    plan.useD03ForNominatedNodes = true;
    const original = JSON.stringify(plan);
    const request = await versionedPlanRequest(plan, doc);
    const entries = [{ id: 'r13-first', request }];
    const future = structuredClone(forecast);
    future.id = 'D03-automne-v2';
    future.issued_at_utc = utcText(time.start + 61);
    future.nodes.b.slots.shift(); // H0 précède l’émission. H1 demeure dans le passé gelé.
    for (const energy of [100, 150]) {
      future.nodes.b.slots[0].prediction_mwh_pcs_0c = energy;
      expect(readForecast(future)).toEqual(future);
      await expect(restorePlanExecutions({ ...plan, forecast: future }, entries, doc))
        .rejects.toThrow('émise au plus tard au début de J');
      expect(JSON.stringify(plan)).toBe(original);
      const [restored] = await restorePlanExecutions(plan, entries, doc);
      expect(restored.request).toEqual(request);
      expect(restored.boundToPlan).toBe(true);
    }
    // Changer seulement la version, sans changer les débits, invalide aussi l’ancien calcul.
    await expect(restorePlanExecutions({ ...plan, forecast: { ...forecast, id: future.id } }, entries, doc))
      .rejects.toThrow('diffère du plan gelé');
    // La validité du cycle couvre les deux décisions. Seul l’âge dépasse la limite.
    const valid_through_utc = utcText(time.start + 120);
    const at = (age: number) => readInitial({ ...plan.initial,
      estimation: { ...estimate, valid_through_utc, decision_utc: utcText(time.start + age) } });
    expect(planRequest({ ...plan, initial: at(60) }, doc).duration_s).toBe(176400);
    expect(() => at(61)).toThrow('périmé');
  });

  it('admet 60 s de fraîcheur et refuse un état périmé, non publié ou incompatible avec la coupure', () => {
    const { plan, estimate, time } = estimatedPlan();
    delete plan.forecast;
    expect(planRequest(plan, doc).duration_s).toBe(176400);
    expect(() => readInitial({ ...plan.initial, estimation: { ...estimate, pressure_age_ms: 1 } })).toThrow('périmé');
    expect(() => readInitial({ ...plan.initial, estimation: { ...estimate, processed_utc: utcText(time.start + 61) } })).toThrow('publié après');
    expect(() => planRequest({ ...plan, cut_s: 59 }, doc)).toThrow('coupure D08');
    plan.nominations[1].issued_at_utc = utcText(time.start + 61);
    expect(() => planRequest(plan, doc)).toThrow('émises au plus tard');
  });

  it('fige les versions du plan et change l’empreinte au remplacement par D03 ou à la renomination', async () => {
    const { plan, estimate, forecast, time } = estimatedPlan();
    const initial = { ...plan, forecast: undefined };
    const baseline = await versionedPlanRequest(initial, doc);
    const earlier = structuredClone(initial);
    expect(baseline.calendar_origin?.source).toMatch(/^D08 · [a-f0-9]{64}$/);
    const d03 = { ...plan, forecast, useD03ForNominatedNodes: true };
    const replaced = await versionedPlanRequest(d03, doc);
    expect(replaced.initial).toEqual(baseline.initial);
    expect(replaced.boundary_profiles.mass_injection_kg_s?.b.points[1]).toEqual({ time_s: 3600, value: -.5 });
    expect(replaced.calendar_origin?.source).not.toEqual(baseline.calendar_origin?.source);
    const variant: Variant = {
      id: 'revision', label: 'Révision', source: 'Habilitation datée', commands: [], outages: [],
      nomination: { ...nominal('J1-v2', time.boundary, time.end, [[0, -1]]), issued_at_utc: estimate.decision_utc },
    };
    const revised = await versionedPlanRequest({ ...d03, variants: [variant] }, doc, variant);
    expect(revised.calendar_origin?.source).not.toEqual(replaced.calendar_origin?.source);
    expect(revised.boundary_profiles.mass_injection_kg_s?.b.points.filter(row => row.time_s < plan.cut_s))
      .toEqual(replaced.boundary_profiles.mass_injection_kg_s?.b.points.filter(row => row.time_s < plan.cut_s));
    if (variant.nomination) variant.nomination.issued_at_utc = utcText(time.start + 61);
    expect(() => planRequest(d03, doc, variant)).toThrow('disponible à l’instant de décision');
    expect(await versionedPlanRequest(earlier, doc)).toEqual(baseline);
  });
});
