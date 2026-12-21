import { describe, expect, it } from 'vitest';
import { dailyInventory, inventoryReview, inventoryTolerance } from './dailyInventory';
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

describe('tolérance de stock aux clôtures publiées', () => {
  it('conserve le premier dépassement et le retour, quelle que soit la page', () => {
    const run = example(Array.from({ length: 14 }, (_, i) => 14 - i), 14 * 86400);
    for (const step of run.steps) step.linepack_kg = step.time_s === 8 * 86400 ? 105 : 99;
    for (const page of [0, 1]) {
      const inventory = dailyInventory(run, page)!;
      expect(inventory.rows[0]!.index).toBe(page ? 1 : 8);
      expect(inventoryReview(inventory, 1)).toEqual({ firstOutside: 8, firstBack: 9, outside: 1, missing: 0, observed: 14 });
      expect(inventoryReview(inventory, 5)?.outside).toBe(0);
    }
    expect(dailyInventory(run, 2)).toBeUndefined();
  });
  it('garde les trous et les doublons en dehors du verdict, sans déduire une date de retour', () => {
    const inventory = dailyInventory(example([2, 3, 3, 4], 4 * 86400))!;
    expect(inventoryReview(inventory, 0)).toEqual({ outside: 2, firstOutside: 2, firstBack: undefined, observed: 2, missing: 2 });
  });
  it('reste borné sur un horizon immense et sans masse initiale vérifiable', () => {
    const run = example([2], 86400 * 1e9);
    run.summary!.initial.linepack_kg.max!.value++;
    const inventory = dailyInventory(run)!;
    expect(inventory.rows).toHaveLength(7);
    expect(inventoryReview(inventory, 1000)).toMatchObject({ missing: 1e9, observed: 0 });
  });
  it('accepte les décimales françaises sans convertir une saisie vide ou négative', () => {
    expect(inventoryTolerance(' 26,25 ')).toBe(26.25);
    expect(inventoryTolerance('0.00')).toBe(0);
    for (const bad of ['', ' ', '-1', '+2', 'NaN', '2,5.4', '3e4', '9'.repeat(310)]) {
      expect(inventoryTolerance(bad)).toBeUndefined();
    }
  });
});
