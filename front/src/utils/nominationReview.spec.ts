import { describe, expect, it } from 'vitest';
import type { NovaResponse } from 'src/services/apiV2';
import { bar, flowRange, pointCsv, reviewPoints, explainProof, describeStations, attemptSummary } from './nominationReview';

type Verified = Extract<NovaResponse['outcome'], { verdict: 'feasible' }>;
const boundary = {
  pressure_pa_abs: 5e6, pressure_anchor: false, delivered_mass_injection_kg_s: -2,
  nominated_mass_injection_kg_s: null, nominated_injection_bounds_kg_s: { min: -3, max: -1 },
};
const sample: Verified = {
  verdict: 'feasible', replay_run_id: 'r', pressure_anchor: 'in',
  boundaries: { in: { ...boundary, pressure_anchor: true, delivered_mass_injection_kg_s: 4,
    nominated_mass_injection_kg_s: 4, nominated_injection_bounds_kg_s: {} }, x: boundary, y: boundary },
  margins: [
    { object: 'x', quantity: 'nominated_pressure', unit: 'Pa', bound: 'min', margin: 20 },
    { object: 'x', quantity: 'nominated_pressure', unit: 'Pa', bound: 'max', margin: 10 },
    { object: 'y', quantity: 'node_pressure', unit: 'Pa', bound: 'max', margin: 5 },
    { object: 'y', quantity: 'nominated_pressure', unit: 'Pa', bound: 'min', margin: 25 },
    { object: 'x', quantity: 'nominated_injection', unit: 'kg/s', bound: 'min', margin: 0 },
    { object: 'y', quantity: 'nominated_pressure', unit: 'kg/s', bound: 'min', margin: 0 },
    { object: 'missing', quantity: 'node_pressure', unit: 'Pa', bound: 'min', margin: -5 },
  ],
};

describe('contrôle des livraisons', () => {
  it('sépare les limites de nomination, du réseau et de débit et conserve les points sans pression nominée', () => {
    const rows = reviewPoints(sample);
    expect(rows.map(p => p.node)).toEqual(['x', 'y', 'in']);
    expect(rows[0].nominated).toMatchObject({ bound: 'max', margin: 10 });
    expect(rows[1].network?.margin).toBe(5);
    expect(rows[1].nominated?.margin).toBe(25);
    expect(rows[2].nominated).toBeUndefined();
    expect(flowRange(rows[0])).toBe('-3 à -1');
    expect(flowRange(rows[2])).toBe('4');
    expect(flowRange({ ...rows[2], lower: undefined })).toBe('≤ 4');
  });
  it('préserve les faibles écarts et les signes, et neutralise les formules CSV', () => {
    const tiny = { ...sample.margins[0], margin: -.25, tolerance_si: 1 };
    const rows = reviewPoints({ ...sample, margins: [tiny] });
    expect(bar(rows[0].nominated!.margin)).toBe('-2,50e-6');
    rows[0].node = ' =1;"test"';
    const csv = pointCsv({ run_id: 'id', model_stamp: { network_sha256: 'sha' } } as NovaResponse, rows);
    expect(csv).toContain('"id";"sha";"\' =1;""test""";-3;-1;-2;5000000;"basse";-0,25;1');
    expect(csv.trim().split('\r\n')).toHaveLength(4);
  });
});

describe('lecture des diagnostics', () => {
  it('explique la preuve tout en gardant la valeur du déficit avant combustible', () => {
    const proof = { verdict: 'infeasible', proof_kind: 'mass_balance', objects: [],
      reason: 'total maximum net injection -65.41666666666669 kg/s below zero beyond 0.000006 kg/s' } as const;
    expect(explainProof({ ...proof, objects: [] })).toContain('65,41667 kg/s');
    expect(explainProof({ ...proof, objects: [], reason: 'unknown' })).not.toContain('kg/s');
    expect(explainProof({ ...proof, objects: [], proof_kind: 'disconnected_exit' })).toContain('aucune entrée');
  });
  it('ne donne pas à un échec local la portée d’une preuve et conserve les commandes inconnues', () => {
    expect(attemptSummary(false, 'local search did not produce a verified point')).toContain('avec ces commandes');
    expect(attemptSummary(false, null)).not.toContain('respecte');
    expect(describeStations('a=in_service, b=forced_bypass')).toEqual(['a · en service', 'b · dérivation forcée']);
    expect(describeStations('a=in_service, b=other')).toEqual(['a=in_service, b=other']);
    expect(describeStations('a=constructor')).toEqual(['a=constructor']);
  });
});
