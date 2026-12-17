import { describe, expect, it } from 'vitest';
import type { NetworkDocument } from '../services/apiV2';
import { b14V1FileDigest, parseActiveDays } from './activeDay';
import { replayCandidates, uniqueReplayDay } from './activeDayReplay';

const digest = 'a'.repeat(64);
const network = { network_id: 'replay-network-local', network_sha256: digest,
  network: { nodes: Array.from({ length: 11 }, (_, i) => ({ id: String(i), kind: 'entry' as const, elevation_m: 0 })), edges: [] },
} satisfies NetworkDocument;
const film = { interpolation: 'linear', points: Array.from({ length: 25 }, (_, hour) => ({ time_s: hour * 3600, value: -1 })) };
const pressure = { interpolation: 'linear', points: Array.from({ length: 25 }, (_, hour) => ({ time_s: hour * 3600, value: 5e6 + hour })) };
const model = { model_options: {}, closure: {}, solver_options: { relative_tolerance: 1e-8, continuity_tolerance: 1e-12 } };

function fixture(version: 'v1' | 'v2') {
  const source = parseActiveDays(JSON.stringify({
    schema_version: 'gazflow-active-day/' + version, duration_s: 86400,
    ...(version === 'v1' ? { model } : {}),
    studies: [11, 40, 135].flatMap(size => ['nominal', 'peak', 'outage'].map(variant => ({
      size, variant, network_sha256: (size === 11 ? 'a' : size === 40 ? 'b' : 'c').repeat(64),
      conditions: { pressure_pa_abs: { '0': 5e6 }, mass_injection_kg_s: { '1': -1 },
        stations: { cs: { command: 'in_service', configuration_id: 'réglage', setpoint: { quantity: 'inlet_pressure_pa_abs', value: 4e6 } } } },
      boundary_profiles: { mass_injection_kg_s: { '1': film }, ...(version === 'v2' ? { pressure_pa_abs: { '0': pressure } } : {}) },
      ...(version === 'v2' ? { model, active: ['cs'], description: 'Consigne vérifiée', candidate_id: 'essai-' + variant } : {}),
    }))),
  }));
  // The actual caller receives this field solely from readActiveDays, after the byte check.
  return { ...source, fileDigest: 'f'.repeat(64) };
}

describe('identification B14 sur un rejeu archivé', () => {
  it('refuse une autre révision et un fichier seulement parsé avant tout appel de comparaison', () => {
    const source = fixture('v1');
    expect(() => replayCandidates(source, { ...network, network_sha256: 'b'.repeat(64) })).toThrow(/révision/);
    expect(() => replayCandidates({ ...source, fileDigest: undefined }, network)).toThrow(/empreinte/);
  });

  it('refuse le réglage altéré, les indices invalides et des consignes ambiguës', () => {
    const candidates = replayCandidates(fixture('v1'), network);
    const verdict = (matches: number[]) => uniqueReplayDay(candidates, [{ network_sha256: digest, matches }], digest);
    expect(() => verdict([])).toThrow(/correspond/);
    expect(() => verdict([0, 1])).toThrow(/ambigu/);
    expect(() => verdict([0, 0])).toThrow(/réponse/);
    expect(() => verdict([3])).toThrow(/réponse/);
    expect(() => uniqueReplayDay(candidates, [{ network_sha256: 'b'.repeat(64), matches: [0] }], digest)).toThrow(/révision/);
  });

  it.each(['v1', 'v2'] as const)('lie une correspondance unique aux trois requêtes exactes du format %s', version => {
    const candidates = replayCandidates(fixture(version), network);
    expect(candidates).toHaveLength(1);
    const [batch] = candidates;
    expect(batch.map(candidate => candidate.day.variant)).toEqual(['nominal', 'peak', 'outage']);
    expect(batch[1].request).not.toHaveProperty('network_id');
    expect(batch[1].request.initial).toEqual({ method: 'steady', conditions: fixture(version).studies[1].conditions });
    expect(batch[1].request.boundary_profiles).toEqual(fixture(version).studies[1].boundary_profiles);
    const day = uniqueReplayDay(candidates, [{ network_sha256: digest, matches: [1] }], digest);
    expect(day.label).toBe('Pointe');
    expect(day.candidate).toBe(version === 'v2' ? 'essai-peak' : undefined);
  });

  it('retrouve le réglage de précision ou le réglage ancien en vérifiant les deux lots complets', () => {
    const source = { ...fixture('v1'), fileDigest: b14V1FileDigest };
    const batches = replayCandidates(source, network);
    expect(batches.map(batch => batch.length)).toEqual([3, 3]);
    expect(batches[1].map(candidate => candidate.request)).toEqual(batches[0].map(({ request }) => ({
      ...request, solver_options: { ...request.solver_options, relative_tolerance: 1e-10 },
    })));
    const report = (matches: number[]) => ({ network_sha256: digest, matches });
    expect(uniqueReplayDay(batches, [report([0]), report([])], digest)).toMatchObject({ variant: 'nominal' });
    expect(uniqueReplayDay(batches, [report([0]), report([])], digest).refinedSolver).toBeUndefined();
    expect(uniqueReplayDay(batches, [report([]), report([2])], digest)).toMatchObject({
      variant: 'outage', refinedSolver: true, campaign: 'B14',
    });
    expect(() => uniqueReplayDay(batches, [report([]), report([])], digest)).toThrow(/correspond/);
    expect(() => uniqueReplayDay(batches, [report([0]), report([0])], digest)).toThrow(/ambigu/);
    expect(() => uniqueReplayDay(batches, [report([0])], digest)).toThrow(/incomplète/);
    expect(() => uniqueReplayDay(batches, [report([0]), report([3])], digest)).toThrow(/incohérente/);
    expect(() => uniqueReplayDay(batches, [report([0]), { network_sha256: 'f'.repeat(64), matches: [] }], digest))
      .toThrow(/révision/);
  });
});
