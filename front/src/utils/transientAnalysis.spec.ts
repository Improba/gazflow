import { describe, expect, it } from 'vitest';
import type { BalanceSummary, TransientResponse, TransientStep } from '../services/apiV2';
import { analysisCsv, analysisRows, comparisonReport, constraintRows, machineSeries, shortestPath, type AnalysisNetwork, type ObjectRef } from './transientAnalysis';
import { batchRun, checkedPressureLimits, missedStockMinimum, verifiedLimits, type ComparisonRun } from './transientComparison';

const network: AnalysisNetwork = {
  nodes: [
    { id: 'a', kind: 'entry', elevation_m: 0 },
    { id: 'b', kind: 'interior', elevation_m: 0, pressure_bounds_pa_abs: { min: 100 } },
    { id: 'c', kind: 'exit', elevation_m: 0 },
    { id: 'isolated', kind: 'exit', elevation_m: 0 },
  ],
  edges: [
    { kind: 'pipe', id: 'tube', from: 'a', to: 'b', length_m: 400, diameter_m: .2, roughness_m: .0001 },
    { kind: 'valve', id: 'vanne', from: 'c', to: 'b' },
  ],
};
const step: TransientStep = {
  time_s: 30, linepack_kg: 15,
  pressure_pa_abs: { a: 104.123456789, b: 90 }, inlet_mass_flow_kg_s: { tube: -2 },
  outlet_mass_flow_kg_s: { tube: 0 }, inlet_normal_flow_m3_s: {}, outlet_normal_flow_m3_s: {},
};
const base: ComparisonRun = { runId: 'v1', networkHash: 'révision1', status: 'converged', steps: [step] };
const empty = { min: null, max: null, coverage: { complete: 0, partial: 0, missing: 2 } };
const extrema = {
  node_pressure_pa_abs: {
    min: { time_s: 15, value: 87, location: { node: 'b' } },
    max: { time_s: 30, value: 104.123456789, location: { node: 'a' } },
    coverage: { complete: 2, partial: 0, missing: 0 },
  },
  element_inlet_flow_kg_s: empty, pipe_pressure_pa_abs: empty, pipe_flow_kg_s: empty,
  pipe_outlet_flow_kg_s: empty, linepack_kg: empty,
};
const summary: BalanceSummary = {
  initial_time_s: 0, requested_end_s: 30, last_accepted_time_s: 30, accepted_steps: 2,
  initial: { ...extrema, node_pressure_pa_abs: empty }, accepted: extrema,
  residual: { signed_kg: 0, absolute_kg: 6, coverage: { complete: 2, partial: 0, missing: 0 } },
  station_outlet_flow_kg_s: empty, station_margin: empty,
  stations: {
    compressor: {
      outlet_kg_s: empty, fuel_kg_s: empty, modes: {},
      margins: [{
        configuration_id: 'montage', equation: 'maximum_power', subject: 'drive', unit: 'watt',
        min_si: -103, scale_si: 100, time_s: 11,
        observed_steps: 2, active_steps: 0, violated_steps: 1, first_violation_s: 11,
      }, {
        configuration_id: 'montage', equation: 'minimum_speed', subject: 'machine', unit: 'revolution_per_second',
        min_si: 0, scale_si: 100, time_s: 15,
        observed_steps: 2, active_steps: 1, violated_steps: 0, first_violation_s: null,
      }],
    },
  },
};

describe('analyse liée des sorties transitoires', () => {
  it('conserve l’orientation du chemin et la distance physique sur les conduites', () => {
    expect(shortestPath(network, 'c', 'a')).toEqual({
      nodes: ['c', 'b', 'a'],
      edges: [{ id: 'vanne', forward: true, length: 0 }, { id: 'tube', forward: false, length: 400 }],
      distances: [0, 0, 400],
    });
    expect(shortestPath(network, 'c', 'isolated')).toBeUndefined();
  });

  it('sépare sorties publiées, extrema et marges avant réduction, pour la bonne révision', () => {
    const run = verifiedLimits({ ...base, summary }, { network_id: 'net', network_sha256: 'révision1', network });
    expect(constraintRows(run).map(({ status, time, source, margin, unit }) => ({ status, time, source, margin, unit })))
      .toEqual([
        { status: 'violation', time: 11, source: 'accepted', margin: -103, unit: 'W' },
        { status: 'violation', time: 15, source: 'accepted', margin: -13, unit: 'Pa' },
        { status: 'active', time: 15, source: 'accepted', margin: 0, unit: 'tr/s' },
        { status: 'violation', time: 30, source: 'published', margin: -10, unit: 'Pa' },
      ]);
    const revised = verifiedLimits({ ...base, summary }, { network_id: 'net', network_sha256: 'révision2', network });
    expect(constraintRows(revised).map(row => row.object?.kind)).toEqual(['station', 'station']);
  });

  it('conserve un intervalle non résolu malgré la convergence et reprend le diagnostic dans le rapport', () => {
    const run: ComparisonRun = {
      ...base, summary,
      events: [{ event_id: 'e', bracket_start_s: 7, trigger_time_s: 15, tolerance_met: false, action_time_s: 20, trigger_value: 104 }],
      monitoring: { status: 'unresolved', unresolved_intervals: [
        { event_id: 'e', start_time_s: 7, end_time_s: 15, reason: 'time_tolerance' },
        { event_id: 'm', start_time_s: 2, end_time_s: 7, reason: 'missing_observation' },
      ] },
      eventActions: { e: 'vanne' },
    };
    expect(constraintRows(run).filter(row => row.status === 'unresolved')).toMatchObject([
      { time: 2, end: 7, label: 'm · Observation manquante' },
      { time: 7, end: 15, object: { kind: 'edge', id: 'vanne' }, label: 'e · Intervalle plus large que la tolérance' },
    ]);
    const report = comparisonReport(base, run, ['Consigne modifiée']);
    expect(report.variant.summary).toEqual(summary);
    expect(report.variant.events).toEqual(run.events);
    expect(report.variant.conditional_monitoring).toEqual(run.monitoring);
    expect(report.reference.conditional_monitoring).toBeNull();
    const archived = batchRun({
      run_id: 'v1', status: 'converged', accepted_steps: [step], model_stamp: { network_sha256: 'révision1' },
      events: run.events, conditional_monitoring: run.monitoring,
    } as TransientResponse);
    expect(archived.monitoring).toEqual(run.monitoring);
    expect(archived.events).toEqual(run.events);
  });

  it('exporte les valeurs exactes et distingue zéro, valeur signée et donnée absente', () => {
    const objects: ObjectRef[] = [{ id: 'a', kind: 'node' }, { id: 'tube', kind: 'edge' }];
    const columns = ['pressure', 'inlet', 'outlet', 'energy'] as const;
    const rows = analysisRows(step, objects, columns);
    expect(rows[1].values).toEqual({ pressure: null, inlet: -2, outlet: 0, energy: null });
    expect(analysisCsv(base, rows, columns)).toContain('"v1","révision1","30","node","a","104.123456789","","",""');
    expect(analysisCsv(base, rows, columns)).toContain('"v1","révision1","30","edge","tube","","-2","0",""');
  });

  it('conserve l’estampille et l’origine disponibles après rejeu dans le rapport comparatif', () => {
    const model = { network_sha256: 'révision1', boundaries_sha256: 'frontières1', version: 'v2' };
    const origin = { start_utc: '2025-10-25T04:00:00Z', source: 'Journée gazière datée' };
    const archived = batchRun({
      run_id: 'rejeu-v1', model_stamp: model, calendar_origin: origin, status: 'converged', accepted_steps: [step],
    } as TransientResponse);
    expect(comparisonReport(base, archived).variant).toMatchObject({
      run_id: 'rejeu-v1', network_sha256: 'révision1', model_stamp: model, calendar_origin: origin,
    });
  });

  it('trace une limite déclarée sans fabriquer de point machine absent', () => {
    const model: AnalysisNetwork = { ...network, edges: [...network.edges, {
      id: 's1', kind: 'compressor_station', from: 'a', to: 'c',
      equipment: { recycle_installed: false, compressors: [{
        kind: 'turbo', id: 'm1', drive_id: 'd1', speed_bounds_per_s: { min: 50, max: 100 },
        characteristic: [
          { speed_per_s: 60, inlet_flow_m3_s: 1, adiabatic_head_j_kg: 4300 },
          { speed_per_s: 70, inlet_flow_m3_s: 2, adiabatic_head_j_kg: 10_000 },
        ], surge_line: [], surge_coefficients: [1, 2, 3],
      }], drives: [], configurations: [] },
    }] };
    const series = machineSeries({ ...base, network: model }, 's1', 'm1', 1);
    expect(series[0].points[0].y).toBeNull();
    expect(series[1].style).toBe('dots');
    expect(series[2].points[0]).toEqual({ x: 1, y: 6000 });
    expect(series[2].points.at(-1)).toEqual({ x: 2, y: 17000 });
  });
});

describe('Limites avant réduction', () => {
  const minimum = { node: 'a', time_s: 15, bound: 'max' as const, boundary_pa_abs: 101, pressure_pa_abs: 119, margin_pa: -18 };
  const limits = { node_count: 3, bounded_nodes: 2, coverage: { complete: 1, partial: 1, missing: 0 },
    violated_steps: 1, minimum, first_violation: minimum };
  const measured = { ...summary, node_pressure_limits: limits };
  it('retrouve le nœud limitant distinct de l’extremum publié, même sans révision locale', () => {
    expect(constraintRows({ ...base, summary: measured }).filter(row => row.unit === 'Pa'))
      .toMatchObject([{ time: 15, margin: -18, source: 'accepted', object: { id: 'a' } }]);
    expect(checkedPressureLimits(measured)?.coverage.partial).toBe(1);
  });
  it('ne dédouble pas la même violation trouvée par les deux bilans', () => {
    const low = { ...minimum, node: 'b', bound: 'min' as const, boundary_pa_abs: 100, pressure_pa_abs: 87, margin_pa: -13 };
    const run = { ...base, limits: network.nodes, summary: { ...summary, node_pressure_limits: { ...limits, minimum: low, first_violation: low } } };
    expect(constraintRows(run).filter(row => row.unit === 'Pa' && row.time === 15)).toHaveLength(1);
  });
  it('écarte les bilans absents ou incohérents', () => {
    expect(checkedPressureLimits(summary)).toBeUndefined();
    for (const change of [{ violated_steps: 0 }, { bounded_nodes: 4 }, { first_violation: null },
      { minimum: { ...minimum, time_s: 32 } }, { minimum: { ...minimum, margin_pa: -22 } }]) {
      expect(checkedPressureLimits({ ...summary, node_pressure_limits: { ...limits, ...change } })).toBeUndefined();
    }
  });
  it('chiffre un creux de stock seulement quand tous les stocks sont observés', () => {
    const stock = { ...extrema.node_pressure_pa_abs, min: { time_s: 15, value: 12, location: 'network' as const } };
    const run = { ...base, summary: { ...summary, accepted: { ...extrema, linepack_kg: stock } } };
    expect(missedStockMinimum(run)).toEqual({ gap: 3, time: 15 });
    expect(missedStockMinimum({ ...run, steps: [] })).toBeUndefined();
    expect(missedStockMinimum({ ...run, steps: [step, { ...step, time_s: 15, linepack_kg: 12 }] })).toBeUndefined();
    expect(missedStockMinimum({ ...base, summary })).toBeUndefined();
  });
});
