import { beforeEach, describe, expect, it } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';

import { useSimulateStore } from './simulate';

describe('useSimulateStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
  });

  it('is empty without result', () => {
    const store = useSimulateStore();
    expect(store.result).toBeNull();
    expect(store.pressureSlips).toEqual([]);
    expect(store.novaVerdict).toBeNull();
    expect(store.novaActive).toBe(false);
  });

  it('reads NoVa views and equipment states from the displayed result', () => {
    const store = useSimulateStore();
    store.result = {
      pressures: { A: 60 },
      flows: { P1: 3 },
      iterations: 4,
      residual: 1e-9,
      equipment_states: [{ pipe_id: 'R1', kind: 'regulator', mode: 'active' }],
      nova_verdict: { feasible: false, deficit_sinks: ['A'], cause: 'PressureDeficit' },
    };
    expect(store.equipmentStates).toHaveLength(1);
    expect(store.novaVerdict?.deficit_sinks).toEqual(['A']);
    expect(store.novaActive).toBe(true);

    store.result = null;
    expect(store.novaActive).toBe(false);
  });
});
