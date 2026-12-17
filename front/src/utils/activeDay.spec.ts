import { describe, expect, it } from 'vitest';
import type { NetworkDocument } from '../services/apiV2';
import { departureCheck, type ComparisonRun } from './transientComparison';
import { buildTransientRequest } from './transientDraft';
import {
  activeDayDraft, activeDayIssues, parseActiveDays, readActiveDays, requireActiveRevision,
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
      solver_options: { integrator: 'tr_bdf2', step_control: { adaptive: false, max_seconds: 300 } },
      closure: { temperature_k: 288.15, max_cell_length_m: 2000, eos: { model: 'ideal_gas' } },
    },
  };
}

describe('journées actives B14', () => {
  it('préserve les commandes, les valeurs SI et tous les pas de publication', () => {
    const source = pack();
    const draft = activeDayDraft(parseActiveDays(JSON.stringify(source)), doc, 'peak');
    const req = buildTransientRequest(draft, doc.network);
    expect(req).toEqual({ network_id: doc.network_id, duration_s: 86400, ...source.model,
      initial: { method: 'steady', conditions: source.studies[1].conditions },
      boundary_profiles: source.studies[1].boundary_profiles });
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
    expect(activeDayIssues(draft.activeDay, { ...refused, status: 'stream_interrupted' }).join(' '))
      .not.toContain('initialisation');
  });
});
