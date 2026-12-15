import { describe, expect, it } from 'vitest';
import { transientOutputs } from './transientOutputs';

describe('transient output selection', () => {
  it('keeps the existing request when the field is empty or cleared', () => {
    expect(transientOutputs(600, null)).toEqual({});
    expect(transientOutputs(600, '')).toEqual({});
  });

  it('can request just the final state without adding any breakpoint', () => {
    expect(transientOutputs(600, 1)).toEqual({ output_mode: 'requested', output_times_s: [] });
  });

  it('requests hourly samples over a day, leaving the endpoint to the solver', () => {
    const outputs = transientOutputs(86_400, 24);
    expect(outputs.output_mode).toBe('requested');
    expect(outputs.output_times_s).toEqual(Array.from({ length: 23 }, (_, i) => (i + 1) * 3600));
  });

  it('keeps fractional instants and excludes time zero', () => {
    expect(transientOutputs(10, 4).output_times_s).toEqual([2.5, 5, 7.5]);
  });

  it.each([0, -2, 1.5, Infinity, NaN, 1e10])('rejects invalid counts before allocation (%s)', count => {
    expect(() => transientOutputs(600, count)).toThrow();
  });
});
