import { describe, expect, it } from 'vitest';
import type { NetworkDocument } from '../services/apiV2';
import { departureCheck, type ComparisonRun } from './transientComparison';
import { buildTransientRequest } from './transientDraft';
import {
  activeDayDraft, activeDayIssues, b14V1FileDigest, parseActiveDays, readActiveDays, requireActiveRevision, supportsActiveDayPrecision,
} from './activeDay';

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
