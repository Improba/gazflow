import { describe, expect, it } from 'vitest';
import { isGreenCase, isRedCase, isUnresolvedCase, violationsOf } from './contingencyViolations';

const violation = {
  node_id: 'exit01',
  pressure_bar: 40,
  threshold_bar: 68,
  deficit_bar: 28,
};

describe('contingencyViolations', () => {
  it('treats a missing violations field as an empty list', () => {
    expect(violationsOf({ converged: true })).toEqual([]);
    expect(violationsOf({ converged: false })).toEqual([]);
  });

  it('returns the violations when present', () => {
    expect(violationsOf({ converged: true, violations: [violation] })).toEqual([violation]);
  });

  it('reads a converged case without violations as green', () => {
    expect(isGreenCase({ converged: true })).toBe(true);
    expect(isRedCase({ converged: true, violations: [] })).toBe(false);
  });

  it('reads a non-converged case as unresolved', () => {
    // Cas réel du backend : retrait de compresseur, non convergé, aucun champ violations.
    expect(isUnresolvedCase({ converged: false })).toBe(true);
    expect(isRedCase({ converged: false })).toBe(false);
    expect(isGreenCase({ converged: false })).toBe(false);
  });

  it('reads an older case with a partial solution as unresolved', () => {
    const result = {
      converged: true,
      solver_result: {
        pressures: {}, flows: {}, iterations: 3, residual: 0,
        demand_scale_achieved: 0.75,
      },
    };
    expect(isUnresolvedCase(result)).toBe(true);
    expect(isGreenCase(result)).toBe(false);
  });

  it('reads a converged case under its bound as red', () => {
    expect(isRedCase({ converged: true, violations: [violation] })).toBe(true);
  });
});
