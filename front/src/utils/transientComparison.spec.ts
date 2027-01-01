import { describe, expect, it } from 'vitest';
import type { BalanceSummary, NetworkDocument, TransientResponse, TransientStep } from '../services/apiV2';
import {
  alignPressure, batchRun, comparisonNodes, coverageLabel, locationLabel, maxPressureDifference,
  nodalExtremaDifference, pressureComparisonReport, pressurePoints, publishedPressureMargin, verifiedLimits,
  type ComparisonRun, type HydraulicExtrema,
} from './transientComparison';
import { buildTransientRequest, copyDraft, inputDifferences, type Draft } from './transientDraft';
import { demandSeries } from './transientDemand';
import { resolutionValue, transientResolution } from './transientResolution';

function step(time_s: number, pressure?: number): TransientStep {
  return {
    time_s, pressure_pa_abs: pressure == null ? {} : { aval: pressure },
    inlet_mass_flow_kg_s: {}, outlet_mass_flow_kg_s: {},
    inlet_normal_flow_m3_s: {}, outlet_normal_flow_m3_s: {}, linepack_kg: 83_000,
  };
}

function result(maxValue: number, transitionS: number, end = 86400): BalanceSummary {
  const empty = { min: null, max: null, coverage: { complete: 0, partial: 0, missing: 2 } };
  const observations: HydraulicExtrema = {
    node_pressure_pa_abs: {
      min: { time_s: 3600, value: 4_900_000, location: { node: 'aval' } },
      max: { time_s: transitionS, value: maxValue, location: { node: 'aval' } },
      coverage: { complete: 2, partial: 0, missing: 0 },
    },
    element_inlet_flow_kg_s: empty, pipe_pressure_pa_abs: empty, pipe_flow_kg_s: empty,
    pipe_outlet_flow_kg_s: empty, linepack_kg: empty,
  };
  return {
    initial_time_s: 0, requested_end_s: 86400, last_accepted_time_s: end, accepted_steps: 2,
    initial: { ...observations, node_pressure_pa_abs: { ...empty, coverage: { ...empty.coverage, missing: 1 } } },
    accepted: observations, residual: { signed_kg: null, absolute_kg: null, coverage: empty.coverage },
    station_outlet_flow_kg_s: empty, station_margin: empty,
  };
}

function run(id: string, steps: TransientStep[], summary?: BalanceSummary, status = 'converged'): ComparisonRun {
  return { runId: id, networkHash: 'reseau-a', steps, summary, status };
}

describe('repères des stations', () => {
  it('distingue la station, la configuration, le sujet et la limite', () => {
    expect(locationLabel({ station: 'est' })).toBe('Station est');
    expect(locationLabel({ station_limit: { station: 'est', configuration_id: 'duo',
      equation: 'maximum_power', subject: 'M1', unit: 'watt' } })).toBe('Station est · duo · M1 · maximum_power');
    expect(locationLabel({ station_limit: { station: 'est', configuration_id: null,
      equation: 'maximum_outlet_pressure', subject: null, unit: 'pascal' } })).toBe('Station est · maximum_outlet_pressure');
  });
});

describe('comparaison d’une journée ODRÉ', () => {
  it('garde le pic du bilan à 7 260 s distinct de la pression réellement restituée par la variante', () => {
    const plateau = run('paliers', [step(3600, 4_900_000), step(7200, 4_999_999)],
      result(5_007_245.593, 7260));
    const smoothed = run('lissé', [step(3600, 4_902_000), step(7260, 5_001_088)],
      result(5_001_088, 7260));
    expect(comparisonNodes(plateau, smoothed)).toEqual(['aval']);
    expect(plateau.summary?.accepted.node_pressure_pa_abs.max).toEqual({
      time_s: 7260, value: 5_007_245.593, location: { node: 'aval' },
    });
    const rows = alignPressure(pressurePoints(plateau.steps, 'aval'), pressurePoints(smoothed.steps, 'aval'));
    expect(rows).toEqual([
      { time: 3600, reference: 4_900_000, variant: 4_902_000, difference: 2000 },
      { time: 7200, reference: 4_999_999, variant: null, difference: null },
      { time: 7260, reference: null, variant: 5_001_088, difference: null },
    ]);
    expect(maxPressureDifference(rows)?.time).toBe(3600);
    expect(nodalExtremaDifference(plateau, smoothed)?.max).toBeCloseTo(-6157.593, 3);
  });

  it('compare des points publiés d’un résultat partiel sans assimiler son bilan à celui d’une journée complète', () => {
    const full = run('journée', [step(3600, 4_900_000), step(7200, 4_999_999)], result(5_007_245.593, 7260));
    const partial = run('arrêt', [step(3600, 4_910_000), step(7200)], result(4_915_000, 3660, 7250), 'not_converged');
    const rows = alignPressure(pressurePoints(full.steps, 'aval'), pressurePoints(partial.steps, 'aval'));
    expect(rows[1]).toEqual({ time: 7200, reference: 4_999_999, variant: null, difference: null });
    expect(maxPressureDifference(rows)?.difference).toBe(10_000);
    expect(nodalExtremaDifference(full, partial)).toBeUndefined();
    expect(partial.summary?.last_accepted_time_s).toBe(7250);
  });

  it('ouvre un résultat historique sans lui attribuer d’extrema ni d’heure de fin déduite', () => {
    const historic = {
      run_id: 'historique', status: 'converged',
      model_stamp: { network_sha256: 'reseau-a' }, accepted_steps: [step(3600, 4_900_000)],
    } as TransientResponse;
    const archived = batchRun(historic, 'réseau');
    expect(archived.summary).toBeUndefined();
    expect(archived.requestedEnd).toBeUndefined();
    expect(archived.lastAcceptedTime).toBeUndefined();
    expect(archived.steps).toEqual(historic.accepted_steps);
  });

  it('n’affiche une marge qu’avec une borne de la bonne révision et une pression publiée', () => {
    const variant = run('journée', [step(3600, 4_900_000), step(7200, 4_999_999), step(86400)]);
    const document: NetworkDocument = {
      network_id: 'fictif', network_sha256: 'reseau-b', network: {
        nodes: [{ id: 'aval', kind: 'exit', elevation_m: 0, pressure_bounds_pa_abs: { min: 4_850_000, max: 4_990_000 } }],
        edges: [],
      },
    };
    expect(publishedPressureMargin(verifiedLimits(variant, document))).toBeUndefined();
    expect(publishedPressureMargin(verifiedLimits(variant, { ...document, network_sha256: 'reseau-a' }))).toEqual({
      value: -9999, time: 7200, node: 'aval', kind: 'max', boundary: 4_990_000,
    });
  });

  it('restitue l’origine précise et la couverture déclarée de l’extremum', () => {
    expect(locationLabel({ pipe_point: { pipe_id: 'tube', point_index: 3 } })).toBe('Conduite tube, point 3');
    expect(locationLabel({ element_inlet: 's1' })).toBe('Entrée de s1');
    expect(coverageLabel({ complete: 2, partial: 1, missing: 1 })).toBe('Partielle · 2/4 complets, 1 partiel');
    expect(coverageLabel({ complete: 0, partial: 0, missing: 0 })).toBe('Indisponible · 0/0');
  });
});

describe('profils de demande de l’éditeur', () => {
  const draft: Draft = {
    networkId: 'conduite', pressureNode: 'amont', pressureBar: 50, duration: 86400, outputCount: 24,
    demandNode: 'aval', mode: 'step',
    points: [{ time: 0, flow: 12 }, { time: 3600, flow: 18 }, { time: 7200, flow: 6 }],
    initialJson: '{}', profilesJson: '{}', modelJson: '',
  };

  it('duplique la journée, lisse le profil sans modifier la référence et conserve les sorties horaires', () => {
    const variant = copyDraft(draft);
    variant.mode = 'centered';
    variant.points[1].flow = 15;
    const reference = buildTransientRequest(draft);
    const changed = buildTransientRequest(variant);
    expect(inputDifferences(draft, variant)).toEqual([
      'Transitions : Paliers → Paliers lissés sur 10 min', 'Demande à 1 h 00 min : 18 kg/s → 15 kg/s',
    ]);
    expect(reference.output_times_s).toEqual(changed.output_times_s);
    expect(changed.output_times_s).toHaveLength(23);
    expect(changed.initial).toEqual({
      method: 'steady', conditions: { pressure_pa_abs: { amont: 5_000_000 }, mass_injection_kg_s: { aval: -12 } },
    });
    expect(reference.boundary_profiles.mass_injection_kg_s?.aval.points[1]).toEqual({ time_s: 3600, value: -18 });
    expect(changed.boundary_profiles.mass_injection_kg_s?.aval).toEqual({ interpolation: 'linear', points: [
      { time_s: 0, value: -12 }, { time_s: 3300, value: -12 }, { time_s: 3900, value: -15 },
      { time_s: 6900, value: -15 }, { time_s: 7500, value: -6 }, { time_s: 86400, value: -6 },
    ] });
  });

  it('préserve l’intégrale des paliers après lissage centré', () => {
    const smoothed = demandSeries(draft.points, 'centered', draft.duration);
    const net = smoothed.points.slice(1).reduce((mass, end, i) => {
      const start = smoothed.points[i];
      return mass + (end.time_s - start.time_s) * (start.value + end.value) / 2;
    }, 0);
    expect(net).toBe(-(3600 * 12 + 3600 * 18 + (86400 - 7200) * 6));
  });

  it('montre un changement de révision qui conserve le même identifiant de réseau', () => {
    expect(inputDifferences(draft, copyDraft(draft), { original: 'sha-a', next: 'sha-b' }))
      .toEqual(['La révision du réseau a changé.']);
    expect(inputDifferences(draft, copyDraft(draft), { original: 'sha-a', next: 'sha-a' }))
      .toEqual([]);
  });

  it('refuse les valeurs absentes, les instants dupliqués et les rampes hors journée', () => {
    expect(() => demandSeries([{ time: 0, flow: '' }], 'step', 86400)).toThrow('chaque demande');
    expect(() => demandSeries([{ time: 0, flow: 2 }, { time: 0, flow: 1 }], 'step', 86400)).toThrow('croissants');
    expect(() => demandSeries([{ time: 0, flow: 2 }, { time: 120, flow: 1 }], 'centered', 86400)).toThrow('lissage');
  });
});

describe('Rapport de comparaison des pressions', () => {
  it('conserve le premier maximum commun avec son signe et sa couverture', () => {
    const rows = alignPressure(
      [{ time: 600, value: 10 }, { time: 300, value: 12 }, { time: 900, value: 120 }],
      [{ time: 300, value: 10 }, { time: 600, value: 12 }],
    );
    expect(pressureComparisonReport('aval', rows)).toEqual({
      node_id: 'aval', common_instant_count: 2,
      maximum_difference: {
        time_s: 300, reference_pa_abs: 12, variant_pa_abs: 10,
        variant_minus_reference_pa: -2, absolute_difference_pa: 2,
      },
    });
  });
  it('distingue une absence de nœud, une absence de comparaison et un écart nul', () => {
    expect(pressureComparisonReport(undefined, [])).toBeNull();
    const points = [{ time: 300, value: 12 }];
    expect(pressureComparisonReport('aval', alignPressure(points, []))).toEqual({
      node_id: 'aval', common_instant_count: 0, maximum_difference: null,
    });
    expect(pressureComparisonReport('aval', alignPressure(points, points))?.maximum_difference)
      .toMatchObject({ time_s: 300, variant_minus_reference_pa: 0, absolute_difference_pa: 0 });
  });
});

describe('résolution du calcul transitoire', () => {
  function reduced() {
    const summary = result(5_000_012, 7200);
    summary.accepted_steps = 4;
    summary.accepted.node_pressure_pa_abs.coverage.complete = 4;
    const steps = [step(10800, 4_999_999), step(86400, 5_000_000)];
    steps[0].pressure_pa_abs.amont = 5_000_011;
    steps[1].pressure_pa_abs.amont = 4_900_001;
    return run('réduit', steps, summary);
  }

  it('compare les deux extrema au même nœud sans prendre les sorties pour des pas', () => {
    const report = transientResolution(reduced());
    expect(report.sample).toEqual({ omitted: 2 });
    expect(report.gaps).toEqual([
      { kind: 'min', node: 'aval', time: 3600, gap: 99_999 },
      { kind: 'max', node: 'aval', time: 7200, gap: 12 },
    ]);
    expect(report.advice).toContain('maillage compatible');
    expect(resolutionValue(0.000012)).toBe('0,000012');
  });

  it('ne signale pas de perte d’amplitude pour un extremum répété', () => {
    const study = reduced();
    study.steps[0].pressure_pa_abs.aval = 5_000_012;
    study.steps[1].pressure_pa_abs.aval = 4_900_000;
    expect(transientResolution(study).gaps).toEqual([]);
  });

  it('signale une comparaison indisponible si le nœud manque, sans extrapoler une couverture partielle', () => {
    const study = reduced();
    delete study.steps[0].pressure_pa_abs.aval;
    expect(transientResolution(study).gaps).toBeUndefined();
    const partial = reduced();
    partial.summary!.accepted.node_pressure_pa_abs.coverage = { complete: 3, partial: 1, missing: 0 };
    expect(transientResolution(partial).gaps).toBeUndefined();
    expect(transientResolution({ ...partial, steps: [] }).gaps).toBeUndefined();
  });

  it('mesure le pas depuis le départ du bilan, y compris si le premier est le plus long', () => {
    const summary = result(5_000_000, 7200, 7200);
    summary.initial_time_s = 30;
    summary.accepted.node_pressure_pa_abs.min!.time_s = 5400;
    summary.requested_end_s = 7200;
    const study = run('complet', [step(5400, 4_900_000), step(7200, 5_000_000)], summary);
    expect(transientResolution(study).sample).toEqual({ omitted: 0, longest: { seconds: 5370, from: 30 } });
    expect(transientResolution({ ...study, steps: [step(7200), step(7200)] }).sample).toBeUndefined();
    expect(transientResolution({ ...study, acceptedCount: 3 }).sample).toBeUndefined();
  });

  it('montre le premier intervalle non résolu même si le calcul converge', () => {
    const study = reduced();
    study.monitoring = { status: 'unresolved', unresolved_intervals: [
      { event_id: 'p2', start_time_s: 30, end_time_s: 31, reason: 'time_tolerance' },
      { event_id: 'p1', start_time_s: 10, end_time_s: 12, reason: 'missing_observation' },
    ] };
    expect(transientResolution(study).first?.event_id).toBe('p1');
    expect(transientResolution(study).advice).toContain('mesure manquante');
    study.monitoring.unresolved_intervals.pop();
    expect(transientResolution(study).advice).toContain('pas plus court');
  });

  it('sépare arrêt partiel, absence de pas, perte du flux et archive ancienne', () => {
    const study = run('arrêt', [step(3600, 4_900_000)], result(5_000_000, 7200, 7200), 'not_converged');
    expect(transientResolution(study).advice).toContain('Ne pas extrapoler');
    expect(transientResolution(study).gaps?.[0].time).toBe(7200);
    const empty = { ...study, steps: [], summary: undefined, acceptedCount: 0 };
    expect(transientResolution(empty).advice).toContain('premier pas');
    expect(transientResolution({ ...empty, status: 'ill_posed' }).advice).toContain('topologie');
    expect(transientResolution({ ...study, status: 'stream_interrupted' }).advice).toContain('archives');
    expect(transientResolution(run('ancien', [step(60)])).advice).toContain('confirmer');
  });
});
