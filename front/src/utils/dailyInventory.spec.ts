import { describe, expect, it } from 'vitest';
import { dailyInventory } from './dailyInventory';
import type { ComparisonRun } from './transientComparison';

function example(days: number[], end = 2 * 86400) {
  const value = { location: 'network', value: 100, time_s: 0 };
  return {
    status: 'converged',
    summary: { initial_time_s: 0, last_accepted_time_s: end, requested_end_s: 10 * 86400,
      initial: { linepack_kg: { min: value, max: { ...value }, coverage: { complete: 1, missing: 0, partial: 0 } } } },
    steps: days.map(index => ({ time_s: index * 86400, linepack_kg: 110 - index * 10,
      pressure_pa_abs: { a: 100000 + index, b: 200000 - index * 20 } })),
  } as unknown as ComparisonRun;
}

describe('stock sur les tranches écoulées de 24 h', () => {
  it('sépare le stock initial des pressions réellement publiées', () => {
    expect(dailyInventory(example([.5, 1, 2]))?.rows).toEqual([
      { index: 1, stock: 100, change: 0 },
      { index: 2, stock: 90, change: -10, pressure: { node: 'b', difference: -20 } },
    ]);
  });
  it('ne comble ni une lacune ni une date ambiguë', () => {
    for (const days of [[1 + 1e-8, 2], [1, 1, 2]]) {
      expect(dailyInventory(example(days))?.rows).toEqual([{ index: 1 }, { index: 2, stock: 90 }]);
    }
  });
  it('refuse la comparaison des pressions lorsque les mêmes nœuds ne sont pas publiés', () => {
    const r = example([1, 2]);
    r.steps[1]!.pressure_pa_abs = { a: 1, c: 2 };
    expect(dailyInventory(r)?.rows[1]).toEqual({ index: 2, stock: 90, change: -10 });
  });
  it('omet une masse initiale incohérente et un stock non fini', () => {
    const r = example([1, 2]);
    r.summary!.initial.linepack_kg.max!.value++;
    r.steps[1]!.linepack_kg = NaN;
    expect(dailyInventory(r)?.rows[0]).toEqual({ index: 1, stock: 100 });
    expect(dailyInventory(r)?.rows[1]?.change).toBeUndefined();
  });
  it('ne prolonge ni une période de 23 h ni une exécution interrompue', () => {
    expect(dailyInventory(example([], 23 * 3600))).toBeUndefined();
    const r = example([1, 2], 25 * 3600);
    r.status = 'ill_posed';
    expect(dailyInventory(r)?.rows).toHaveLength(1);
    r.status = 'running';
    expect(dailyInventory(r)).toBeUndefined();
  });
  it('conserve la borne de départ des sept dernières tranches', () => {
    const result = dailyInventory(example([1, 2, 3, 4, 5, 6, 7, 8], 8 * 86400));
    expect(result?.rows).toHaveLength(7);
    expect(result?.rows[0]?.change).toBe(-10);
    expect(result?.first).toBe(2);
  });
});
