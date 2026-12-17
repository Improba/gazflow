import { describe, expect, it } from 'vitest';
import type { NetworkDocument } from '../services/apiV2';
import { departureCheck, type ComparisonRun } from './transientComparison';
import { buildTransientRequest } from './transientDraft';
import {
  activeDayDraft, activeDayIssues, b14V1FileDigest, daySpeedRpm, parseActiveDays, readActiveDays, requireActiveRevision, supportsActiveDayPrecision,
} from './activeDay';
import { replayCandidates, uniqueReplayDay } from './activeDayReplay';

const digest = 'a'.repeat(64);
const doc: NetworkDocument = {
  network_id: 'réseau-local', network_sha256: digest,
  network: {
    nodes: Array.from({ length: 11 }, (_, i) => ({
      id: i === 0 ? 'entrée' : String(i), kind: i === 0 ? 'entry' : 'exit', elevation_m: 0,
    })),
    edges: [{ id: 'cs', kind: 'compressor_station', from: 'entrée', to: '1' }],
  },
};
function pack() {
  const studies = [11, 40, 135].flatMap(size => ['nominal', 'peak', 'outage'].map(variant => ({
    size, variant, network_sha256: size === 11 ? digest : size === 40 ? 'b'.repeat(64) : 'c'.repeat(64),
    conditions: {
      pressure_pa_abs: { entrée: 6e6 },
      mass_injection_kg_s: { '1': -10 },
      stations: { cs: { command: 'in_service', configuration_id: 'exemple',
        setpoint: { quantity: 'speed_per_s', machine_id: 'test', value: 100 } } },
    },
    boundary_profiles: { mass_injection_kg_s: { '1': {
      interpolation: 'linear',
      points: Array.from({ length: 25 }, (_, h) => ({ time_s: h * 3600, value: h === 6 && variant === 'peak' ? -11 : -10 })),
    } } },
  })));
  return {
    studies, schema_version: 'gazflow-active-day/v1', duration_s: 86400,
    model: {
      model_options: { eos: 'ideal_gas', friction: 'nikuradse' },
      solver_options: { integrator: 'tr_bdf2', relative_tolerance: 1e-8, continuity_tolerance: 1e-12,
        step_control: { adaptive: false, max_seconds: 300 } },
      closure: { temperature_k: 288.15, max_cell_length_m: 2000, eos: { model: 'ideal_gas' } },
    },
  };
}

function calibratedPack() {
  const { studies, model, duration_s } = pack();
  return {
    schema_version: 'gazflow-active-day/v2', duration_s,
    studies: studies.map(study => ({
      ...study,
      candidate_id: `sélection-${study.size}-${study.variant}`,
      active: ['cs'],
      description: 'Consigne de soutien à l’entrée. La source secondaire est maintenue à 2 kg/s.',
      model: {
        ...model,
        solver_options: {
          ...model.solver_options,
          relative_tolerance: study.variant === 'peak' ? 1e-10 : 1e-8,
          continuity_tolerance: study.variant === 'peak' ? 1e-13 : 1e-12,
        },
      },
      conditions: {
        ...study.conditions,
        pressure_pa_abs: { entrée: 6_000_003.123456789 },
        mass_injection_kg_s: { ...study.conditions.mass_injection_kg_s, '2': 2 },
        stations: { cs: { ...study.conditions.stations.cs, setpoint: { quantity: 'inlet_pressure_pa_abs', value: 4.8e6 } } },
      },
      boundary_profiles: {
        ...study.boundary_profiles,
        pressure_pa_abs: { entrée: {
          interpolation: 'linear',
          points: Array.from({ length: 25 }, (_, h) => ({ time_s: h * 3600, value: h === 6 ? 6.1e6 : 6_000_003.123456789 })),
        } },
      },
    })),
  };
}

const serviceStation = 'CS02_N04_N05';
const serviceMachine = 'T_CS2_M4_2';
const serviceSpeed = 91.66666666666667;

function servicePack() {
  const { studies, duration_s } = calibratedPack();
  return {
    schema_version: 'gazflow-active-day/v3', duration_s,
    studies: studies.filter(study => study.size === 11).map(study => ({
      ...study,
      candidate_id: `11-service-${study.variant}`,
      active: [serviceStation],
      conditions: {
        ...study.conditions,
        stations: { [serviceStation]: { command: 'in_service', configuration_id: 'exemple',
          setpoint: { quantity: 'speed_per_s', machine_id: serviceMachine, value: serviceSpeed } } },
      },
      boundary_profiles: {
        ...study.boundary_profiles,
        ...(study.variant === 'peak' ? {
          station_speed_per_s: { [serviceStation]: {
            interpolation: 'linear',
            points: Array.from({ length: 25 }, (_, hour) => ({
              time_s: hour * 3600, value: hour === 6 ? 93.04166666666667 : serviceSpeed,
            })),
          } },
        } : {}),
      },
    })),
  };
}

describe('journées actives B14', () => {
  it('préserve les commandes, les valeurs SI et tous les pas de publication', () => {
    const source = pack();
    const draft = activeDayDraft(parseActiveDays(JSON.stringify(source)), doc, 'peak');
    const request = { network_id: doc.network_id, duration_s: 86400, ...source.model,
      initial: { method: 'steady', conditions: source.studies[1].conditions },
      boundary_profiles: source.studies[1].boundary_profiles };
    expect(draft.activeDay.request).toEqual(request);
    expect(buildTransientRequest(draft, doc.network)).toEqual(request);
    expect(draft.activeDay?.withdrawal[6]).toBe(11);
    expect(draft.activeDay?.stations).toEqual(['cs']);
  });

  it('refuse une autre révision même si le nom du réseau reste identique', () => {
    const days = parseActiveDays(JSON.stringify(pack()));
    const other = { ...doc, network_sha256: '0'.repeat(64) };
    expect(() => activeDayDraft(days, other, 'outage')).toThrow('révision');
    const draft = activeDayDraft(days, doc, 'nominal');
    expect(() => requireActiveRevision(draft, other)).toThrow('révision');
  });

  it('change seulement la tolérance relative du témoin v1 au 11 et retrouve le défaut après réinitialisation', () => {
    const source = parseActiveDays(JSON.stringify(pack()));
    const verified = { ...source, fileDigest: b14V1FileDigest };
    const standard = activeDayDraft(verified, doc, 'peak').activeDay;
    const adjusted = activeDayDraft(verified, doc, 'peak', true).activeDay;
    expect(adjusted).toMatchObject({ refinedSolver: true, label: standard.label, fileDigest: standard.fileDigest });
    expect(adjusted.request).toEqual({
      ...standard.request, solver_options: { ...standard.request.solver_options, relative_tolerance: 1e-10 },
    });
    expect(activeDayDraft(verified, doc, 'peak').activeDay).toEqual(standard);
    expect(() => activeDayDraft(source, doc, 'peak', true)).toThrow(/fichier B14 v1 vérifié/);
    const otherDigest = { ...source, fileDigest: 'f'.repeat(64) };
    expect(() => activeDayDraft(otherDigest, doc, 'peak', true)).toThrow(/fichier B14 v1 vérifié/);
    const calibrated = { ...parseActiveDays(JSON.stringify(calibratedPack())), fileDigest: b14V1FileDigest };
    expect(supportsActiveDayPrecision(calibrated, doc)).toBe(false);
    expect(() => activeDayDraft(calibrated, doc, 'peak', true)).toThrow(/fichier B14 v1 vérifié/);
    for (const [size, hash] of [[40, 'b'], [135, 'c']] as const) {
      const other = { ...doc, network_sha256: hash.repeat(64), network: { ...doc.network,
        nodes: Array.from({ length: size }, (_, i) => ({ id: String(i), kind: 'exit' as const, elevation_m: 0 })) } };
      expect(supportsActiveDayPrecision(verified, other)).toBe(false);
      expect(() => activeDayDraft(verified, other, 'peak', true)).toThrow(/GasLib-11/);
    }
  });

  it('refuse les journées absentes, permutées entre réseaux ou répétées', () => {
    const source = pack();
    source.studies[0].variant = 'peak';
    expect(() => parseActiveDays(JSON.stringify(source))).toThrow();
    source.studies.pop();
    expect(() => parseActiveDays(JSON.stringify(source))).toThrow();
    const swapped = pack();
    swapped.studies[2].network_sha256 = swapped.studies[3].network_sha256;
    expect(() => parseActiveDays(JSON.stringify(swapped))).toThrow();
  });

  it('refuse le raccourcissement du profil et les fichiers modifiés', async () => {
    const source = pack();
    source.studies[0].boundary_profiles.mass_injection_kg_s[1].points.pop();
    expect(() => parseActiveDays(JSON.stringify(source))).toThrow();
    await expect(readActiveDays(new Blob([JSON.stringify(source)]))).rejects.toThrow();
  });

  it('conserve sans reconversion la pression pilotée, le réglage de station et le modèle par étude B14-BIS', () => {
    const source = calibratedPack();
    const selected = source.studies[1];
    const draft = activeDayDraft(parseActiveDays(JSON.stringify(source)), doc, 'peak');
    expect(draft.activeDay.request).toEqual({ network_id: doc.network_id, duration_s: 86400, ...selected.model,
      initial: { method: 'steady', conditions: selected.conditions }, boundary_profiles: selected.boundary_profiles });
    expect(draft.activeDay).toMatchObject({
      campaign: 'B14-BIS', candidate: selected.candidate_id, description: selected.description, stations: ['cs'],
    });
    expect(draft.activeDay.pressures[0].hourlyPa[6]).toBe(6.1e6);
    expect(draft.activeDay.withdrawal[6]).toBe(11);
  });

  it('refuse une consigne de pression incohérente et une station déclarée active que les commandes ne mettent pas en service', () => {
    const noPressure = calibratedPack();
    noPressure.studies[0].boundary_profiles.pressure_pa_abs.entrée.points[0].value += 1;
    expect(() => parseActiveDays(JSON.stringify(noPressure))).toThrow('profil de pression');
    const displacedKnot = calibratedPack();
    displacedKnot.studies[0].boundary_profiles.pressure_pa_abs.entrée.points[6].time_s += 10;
    expect(() => parseActiveDays(JSON.stringify(displacedKnot))).toThrow('profil de pression');
    const wrongStation = calibratedPack();
    wrongStation.studies[0].active = ['autre-groupe'];
    expect(() => parseActiveDays(JSON.stringify(wrongStation))).toThrow('commandes en service diffèrent');
    const omitted = calibratedPack();
    omitted.studies.pop();
    expect(() => parseActiveDays(JSON.stringify(omitted))).toThrow();
  });

  it('refuse un B14-BIS structurellement valide dont les octets ne font pas partie des empreintes admises', async () => {
    const text = JSON.stringify(calibratedPack());
    expect(parseActiveDays(text).schema_version).toBe('gazflow-active-day/v2');
    await expect(readActiveDays(new Blob([text]))).rejects.toThrow('Empreinte B14 différente');
  });

  it('conserve les consignes SI de la pointe B14-SERVICE en préparation et à la reprise', () => {
    const raw = servicePack();
    const data = parseActiveDays(JSON.stringify(raw));
    const peak = raw.studies[1];
    const draft = activeDayDraft(data, doc, 'peak');
    expect(draft.activeDay).toMatchObject({ campaign: 'B14-SERVICE', candidate: '11-service-peak' });
    expect(draft.activeDay.request).toEqual({
      ...peak.model, network_id: doc.network_id, duration_s: raw.duration_s,
      initial: { method: 'steady', conditions: peak.conditions }, boundary_profiles: peak.boundary_profiles,
    });
    expect(daySpeedRpm(draft.activeDay.stationSpeeds[0].hourlyPerS[6]).replace(/\s/g, '')).toBe('5582,5');
    expect(activeDayDraft(data, doc, 'outage').activeDay.stationSpeeds).toEqual([]);
    expect(supportsActiveDayPrecision({ ...data, fileDigest: b14V1FileDigest }, doc)).toBe(false);
    expect(() => replayCandidates(data, doc)).toThrow('empreinte');
    const batches = replayCandidates({ ...data, fileDigest: 'f'.repeat(64) }, doc);
    expect(batches).toHaveLength(1);
    expect(batches[0].map(candidate => candidate.day.candidate)).toEqual([
      '11-service-nominal', '11-service-peak', '11-service-outage',
    ]);
    expect(batches[0][1].request.boundary_profiles).toEqual(peak.boundary_profiles);
    expect(uniqueReplayDay(batches, [{ network_sha256: digest, matches: [1] }], digest)).toEqual({
      ...draft.activeDay, fileDigest: 'f'.repeat(64),
    });
    expect(() => uniqueReplayDay(batches, [{ network_sha256: digest, matches: [] }], digest)).toThrow('correspond');
  });

  it.each([
    ['profil absent', (source: ReturnType<typeof servicePack>) => { delete source.studies[1].boundary_profiles.station_speed_per_s; }],
    ['mauvaise machine', (source: ReturnType<typeof servicePack>) => {
      source.studies[1].conditions.stations[serviceStation].setpoint.machine_id = 'autre';
    }],
    ['départ incohérent', (source: ReturnType<typeof servicePack>) => {
      source.studies[1].boundary_profiles.station_speed_per_s![serviceStation].points[0].value = 1;
    }],
    ['heure perdue', (source: ReturnType<typeof servicePack>) => {
      source.studies[1].boundary_profiles.station_speed_per_s![serviceStation].points.pop();
    }],
    ['interpolation discontinue', (source: ReturnType<typeof servicePack>) => {
      source.studies[1].boundary_profiles.station_speed_per_s![serviceStation].interpolation = 'hold';
    }],
    ['hors pointe', (source: ReturnType<typeof servicePack>) => {
      source.studies[0].boundary_profiles.station_speed_per_s = source.studies[1].boundary_profiles.station_speed_per_s;
    }],
    ['autre réseau', (source: ReturnType<typeof servicePack>) => { source.studies[1].size = 40; }],
    ['réglage permuté', (source: ReturnType<typeof servicePack>) => {
      source.studies[1].candidate_id = '11-service-outage';
    }],
  ] as const)('refuse un fichier B14-SERVICE incohérent avec le protocole : %s', (_, alter) => {
    const source = servicePack();
    alter(source);
    expect(() => parseActiveDays(JSON.stringify(source))).toThrow(/profil|vitesse|B14|réglage/);
  });

  it('refuse les profils de vitesse dans les anciens fichiers et les octets v3 non approuvés', async () => {
    const old = calibratedPack();
    const speeds = servicePack().studies[1].boundary_profiles.station_speed_per_s;
    const changed = { ...old.studies[1].boundary_profiles, station_speed_per_s: speeds };
    expect(() => parseActiveDays(JSON.stringify({
      ...old, studies: old.studies.map((study, index) => index === 1 ? { ...study, boundary_profiles: changed } : study),
    }))).toThrow('profils B14 non reconnus');
    await expect(readActiveDays(new Blob([JSON.stringify(servicePack())]))).rejects.toThrow('Empreinte B14 différente');
  });

  it('exige une marge de consigne active sur tous les pas acceptés de la pointe', () => {
    const data = parseActiveDays(JSON.stringify(servicePack()));
    const peak = activeDayDraft(data, doc, 'peak').activeDay;
    const nominal = activeDayDraft(data, doc, 'nominal').activeDay;
    const run: ComparisonRun = { runId: 'exemple', networkHash: digest, status: 'converged', steps: [] };
    const coverage = { complete: 0, partial: 0, missing: 288 };
    const empty = { min: null, max: null, coverage };
    const extrema = {
      node_pressure_pa_abs: empty, element_inlet_flow_kg_s: empty, pipe_pressure_pa_abs: empty,
      pipe_flow_kg_s: empty, pipe_outlet_flow_kg_s: empty, linepack_kg: empty,
    };
    const margin = {
      equation: 'setpoint' as const, subject: serviceMachine, observed_steps: 288, active_steps: 288, violated_steps: 0,
      configuration_id: 'exemple', unit: 'revolution_per_second' as const, min_si: 0, scale_si: 1,
      time_s: 300, first_violation_s: null,
    };
    const withMargin = (value: typeof margin): ComparisonRun => ({ ...run, summary: {
      initial_time_s: 0, requested_end_s: 86_400, last_accepted_time_s: 86_400, accepted_steps: 288,
      initial: extrema, accepted: extrema, residual: { signed_kg: 0, absolute_kg: 0, coverage },
      station_outlet_flow_kg_s: empty, station_margin: empty,
      stations: { [serviceStation]: { modes: { compression: 288 }, margins: [value], fuel_kg_s: empty, outlet_kg_s: empty } },
    } });
    const mentionsSpeed = (day: typeof peak, result: ComparisonRun) =>
      activeDayIssues(day, result).some(issue => issue.includes('suivi de la consigne de vitesse'));
    expect(mentionsSpeed(peak, run)).toBe(true);
    expect(mentionsSpeed(nominal, run)).toBe(false);
    expect(mentionsSpeed(peak, withMargin({ ...margin, active_steps: 287 }))).toBe(true);
    expect(mentionsSpeed(peak, withMargin({ ...margin, observed_steps: 287 }))).toBe(true);
    expect(mentionsSpeed(peak, withMargin({ ...margin, violated_steps: 1 }))).toBe(true);
    expect(mentionsSpeed(peak, withMargin(margin))).toBe(false);
  });

  it('ne transforme pas une couverture insuffisante en succès', () => {
    const draft = activeDayDraft(parseActiveDays(JSON.stringify(pack())), doc, 'nominal');
    const run: ComparisonRun = { runId: 'exemple', networkHash: digest, status: 'converged', steps: [] };
    expect(activeDayIssues(draft.activeDay, run).join(' ')).toContain('24 h');
    const initial = {
      is_equilibrium: false, scaled_residual: .2, relative_mass_imbalance: 0,
      max_relative_pressure_mismatch: 0, max_relative_density_mismatch: 0,
    };
    expect(activeDayIssues(draft.activeDay, run).join(' ')).toContain('Équilibre initial indisponible');
    expect(departureCheck(undefined)).toBeUndefined();
    expect(departureCheck({ ...initial, scaled_residual: -1 })).toBeUndefined();
    expect(departureCheck({ ...initial, relative_mass_imbalance: Number.NaN })).toBeUndefined();
    expect(departureCheck(initial)).toEqual(initial);
    const changed = { ...run, equilibrium: initial };
    expect(activeDayIssues(draft.activeDay, changed).join(' ')).toContain('Départ hors équilibre');
    const balanced = { ...run, equilibrium: { ...initial, is_equilibrium: true, scaled_residual: 0 } };
    expect(activeDayIssues(draft.activeDay, balanced).join(' ')).not.toContain('équilibre');
    const refused = { ...run, status: 'not_converged', acceptedCount: 0, reason: 'Newton merit function stalled' };
    const messages = activeDayIssues(draft.activeDay, refused);
    expect(messages).toHaveLength(1);
    expect(messages[0]).toContain('Aucun pas accepté');
    expect(messages[0]).toContain(refused.reason);
    expect(activeDayIssues({ ...draft.activeDay, refinedSolver: true }, refused)).toEqual(messages);
    expect(activeDayIssues(draft.activeDay, { ...refused, status: 'stream_interrupted' }).join(' '))
      .not.toContain('initialisation');
  });
});
