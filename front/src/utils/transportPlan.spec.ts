import { describe, expect, it } from 'vitest';
import type { NetworkDocument, TransientResponse, TransientStep } from '../services/apiV2';
import { planOutcome, planRequest, readInitial, readNomination, twoGasDays, utcText,
  type InitialFile, type NominationFile, type Plan, type Variant } from './transportPlan';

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
    delete incomplete.initial.initial.pipe_profiles.tube;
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
