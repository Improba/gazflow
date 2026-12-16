import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createPinia, setActivePinia } from 'pinia';
import type { WsServerMessage } from 'src/services/ws';
import type { api } from 'src/services/api';

const wsSpies = vi.hoisted(() => ({
  connect: vi.fn(async () => {}),
  startSimulation: vi.fn(),
  cancelSimulation: vi.fn(),
  dispatch: (() => {}) as (message: WsServerMessage) => void,
}));

const apiSpies = vi.hoisted(() => ({
  exportSimulation: vi.fn(async () => new Blob(['{}'], { type: 'application/json' })),
  runNovaCapacity: vi.fn<typeof api.runNovaCapacity>(async () => [
    {
      sink_id: 'sink_88',
      nominal_q_m3s: 12.5,
      max_feasible_q_m3s: 7.8,
      feasible_fraction: 0.624,
      pressure_lower_bar: 26.01325,
      pressure_at_max_bar: 26.0,
      pressure_shortfall_bar: 0.0,
      residual_at_max_m3s: 1.2,
      bisection_steps: 6,
      feasible_at_nominal: false,
    },
  ]),
  getCompressorMapMode: vi.fn(async () => ({ mode: 'legacy' as const })),
  setCompressorMapMode: vi.fn(async (mode: 'legacy' | 'measurement' | 'biquadratic') => ({
    mode,
  })),
  getCompressorOperatingPoints: vi.fn(async () => ({ points: [] })),
  applyNovaRun: vi.fn(async () => ({
    run_id: 'run-wp-1',
    dataset_id: 'test',
    scenario_id: 'nom',
    kind: 'validate',
    demands: { exit01: -1 },
    pressures: { entry01: 70, exit01: 40 },
    flows: { p1: 10 },
    iterations: 12,
    residual: 1e-4,
    warnings: ['Point établi par IPOPT (modèle in-repo).'],
    demand_scale_achieved: 1,
    pressure_slips: [],
    pressure_margins: [],
    boundary_supply: [],
    sink_diagnostics: [],
    nova_verdict: {
      feasible: true,
      deficit_sinks: [],
      cause: 'Feasible',
      solver_signature: 'IpoptEscalation',
    },
  })),
}));

const notifySpy = vi.hoisted(() => vi.fn());

vi.mock('quasar', () => ({
  Notify: { create: notifySpy },
}));

const networkStoreMock = vi.hoisted(() => ({
  nodes: [{ id: 'N1' }, { id: 'N2' }] as {
    id: string;
    flow_min_m3s?: number | null;
    flow_max_m3s?: number | null;
  }[],
  gas: {
    composition: { ch4: 0.97, c2h6: 0.01, co2: 0.01, n2: 0.01, h2: 0 },
  },
  fetchNetwork: vi.fn(async () => {}),
}));

vi.mock('src/services/ws', async (importOriginal) => ({
  ...await importOriginal<typeof import('src/services/ws')>(),
  SimulationWsClient: class {
    constructor({ onMessage }: { onMessage: (message: WsServerMessage) => void }) {
      wsSpies.dispatch = onMessage;
    }
    connect = wsSpies.connect;
    startSimulation = wsSpies.startSimulation;
    cancelSimulation = wsSpies.cancelSimulation;
  },
}));

vi.mock('src/services/api', () => ({
  api: {
    exportSimulation: apiSpies.exportSimulation,
    runNovaCapacity: apiSpies.runNovaCapacity,
    getCompressorMapMode: apiSpies.getCompressorMapMode,
    setCompressorMapMode: apiSpies.setCompressorMapMode,
    getCompressorOperatingPoints: apiSpies.getCompressorOperatingPoints,
    applyNovaRun: apiSpies.applyNovaRun,
  },
}));

vi.mock('src/stores/network', () => ({
  useNetworkStore: () => networkStoreMock,
}));

import { useSimulateStore } from './simulate';
import { useNominationStore } from './nomination';

describe('useSimulateStore', () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    networkStoreMock.nodes = [{ id: 'N1' }, { id: 'N2' }];
    wsSpies.connect.mockClear();
    wsSpies.startSimulation.mockClear();
    wsSpies.cancelSimulation.mockClear();
    apiSpies.exportSimulation.mockClear();
    apiSpies.runNovaCapacity.mockClear();
    apiSpies.applyNovaRun.mockClear();
    networkStoreMock.fetchNetwork.mockClear();
    notifySpy.mockClear();
  });

  it.each([
    { converged: false, demand_scale_achieved: 1 },
    { converged: true, demand_scale_achieved: 0.75 },
    { converged: true, demand_scale_achieved: 1.05 },
  ])('marks an incomplete solver result unresolved (%o)', async (completion) => {
    const store = useSimulateStore();
    await store.runSimulation(undefined, { scenario_id: 'nom' });
    wsSpies.dispatch({
      type: 'converged',
      run_id: store.currentRunId!,
      seq: 1,
      total_ms: 10,
      result: {
        ...completion,
        pressures: { N1: 50 },
        flows: { P1: 10 },
        iterations: 3,
        residual: 0.01,
      },
      nova_verdict: { feasible: true, deficit_sinks: [], cause: 'Feasible' },
    });

    expect(store.status).toBe('unresolved');
    expect(store.loading).toBe(false);
    expect(store.result).toBeNull();
    expect(store.livePressures).toEqual({});
    expect(store.liveFlows).toEqual({});
    expect(store.novaVerdict).toBeNull();
    expect(store.sessionVerdictFor('nom')).toBeNull();
  });

  it('marks divergence without a terminal solution as unresolved and clears the live preview', async () => {
    const store = useSimulateStore();
    await store.runSimulation();
    const runId = store.currentRunId!;
    wsSpies.dispatch({
      type: 'snapshot', run_id: runId, seq: 1, iter: 1,
      pressures: { N1: 50 }, flows: { P1: 10 },
    });
    expect(store.livePressures).toEqual({ N1: 50 });

    wsSpies.dispatch({ type: 'cancelled', run_id: runId, seq: 2, reason: 'diverged' });

    expect(store.status).toBe('unresolved');
    expect(store.livePressures).toEqual({});
    expect(store.liveFlows).toEqual({});
  });

  it('passes warm-start pressures from previous result', async () => {
    const store = useSimulateStore();
    store.result = {
      pressures: { J: 68.2, A: 65.1 },
      flows: { P1: 10.0 },
      iterations: 12,
      residual: 1e-5,
    };

    await store.runSimulation({ A: -5, B: -5 });

    expect(wsSpies.connect).toHaveBeenCalledTimes(1);
    expect(wsSpies.startSimulation).toHaveBeenCalledTimes(1);
    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.options.initial_pressures).toEqual({ J: 68.2, A: 65.1 });
  });

  it('applies continuation_scales and adaptive timeout for large networks', async () => {
    networkStoreMock.nodes = Array.from({ length: 582 }, (_, i) => ({ id: `N${i}` }));
    const store = useSimulateStore();

    await store.runSimulation();

    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.options.continuation_scales).toEqual([0.05, 0.1, 0.2, 0.4, 0.7, 1.0]);
    expect(payload.options.timeout_ms).toBe(180_000);
    expect(payload.options.robust_mode).toBe(true);
  });

  it('uses robust continuation preset when robustMode is enabled', async () => {
    networkStoreMock.nodes = [{ id: 'N1' }];
    const store = useSimulateStore();
    store.robustMode = true;

    await store.runSimulation();

    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.options.robust_mode).toBe(true);
    expect(payload.options.continuation_scales).toEqual([0.3, 0.6, 1.0]);
    expect(payload.options.timeout_ms).toBeGreaterThanOrEqual(120_000);
  });

  it('does not export when simulation is not converged', async () => {
    const store = useSimulateStore();
    store.currentRunId = 'run-123';
    store.status = 'running';

    await store.exportResult('json');

    expect(apiSpies.exportSimulation).not.toHaveBeenCalled();
  });

  it('exports converged result and triggers browser download', async () => {
    const store = useSimulateStore();
    store.currentRunId = 'run-456';
    store.status = 'converged';

    const click = vi.fn();
    const remove = vi.fn();
    const anchor = {
      href: '',
      download: '',
      click,
      remove,
    } as unknown as HTMLAnchorElement;

    const appendChild = vi.fn();
    const originalDocument = (globalThis as Record<string, unknown>).document;
    Object.defineProperty(globalThis, 'document', {
      value: {
        createElement: vi.fn(() => anchor),
        body: { appendChild },
      },
      configurable: true,
    });

    const createObjectUrl = vi.fn(() => 'blob:mock');
    const revokeObjectUrl = vi.fn();
    const originalCreateObjectUrl = URL.createObjectURL;
    const originalRevokeObjectUrl = URL.revokeObjectURL;
    URL.createObjectURL = createObjectUrl;
    URL.revokeObjectURL = revokeObjectUrl;

    try {
      await store.exportResult('csv');
      expect(apiSpies.exportSimulation).toHaveBeenCalledWith('run-456', 'csv');
      expect(appendChild).toHaveBeenCalledTimes(1);
      expect(anchor.download).toBe('run-456.csv');
      expect(click).toHaveBeenCalledTimes(1);
      expect(remove).toHaveBeenCalledTimes(1);
      expect(revokeObjectUrl).toHaveBeenCalledWith('blob:mock');
    } finally {
      URL.createObjectURL = originalCreateObjectUrl;
      URL.revokeObjectURL = originalRevokeObjectUrl;
      Object.defineProperty(globalThis, 'document', {
        value: originalDocument,
        configurable: true,
      });
    }
  });

  it('rerunLastSimulation replays stored demands and mode', async () => {
    const store = useSimulateStore();
    await store.runSimulation(
      { A: -3 },
      { mode: 'check', capacity_bounds: { A: { min: -10, max: 0 } } },
    );
    store.loading = false;
    wsSpies.startSimulation.mockClear();
    await store.rerunLastSimulation();
    expect(wsSpies.startSimulation).toHaveBeenCalledTimes(1);
    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.demands).toEqual({ A: -3 });
    expect(payload.mode).toBe('check');
  });

  it('runSinkCapacity populates sinkCapacity from the API with deficit sink ids', async () => {
    const store = useSimulateStore();
    store.activeScenarioId = 'nomination_mild_618';
    store.novaVerdict = { feasible: false, deficit_sinks: ['sink_88'], cause: 'PressureReachability' };
    store.sinkDiagnostics = [
      {
        node_id: 'sink_88',
        trace: [],
        max_upstream_pressure_bar: 24.0,
        required_lower_bar: 26.01325,
        supply_gap_bar: 2.01325,
      },
    ];

    await store.runSinkCapacity(['sink_88']);

    expect(apiSpies.runNovaCapacity).toHaveBeenCalledTimes(1);
    const arg = apiSpies.runNovaCapacity.mock.calls[0]?.[0];
    expect(arg.scenario_id).toBe('nomination_mild_618');
    expect(arg.sink_ids).toEqual(['sink_88']);
    expect(store.sinkCapacity).toHaveLength(1);
    expect(store.sinkCapacity[0].sink_id).toBe('sink_88');
    expect(store.capacityLoading).toBe(false);
  });

  it('runSinkCapacity defaults to deficit sinks from diagnostics when ids omitted', async () => {
    const store = useSimulateStore();
    store.activeScenarioId = 'nomination_mild_618';
    store.sinkDiagnostics = [
      {
        node_id: 'sink_42',
        trace: [],
        max_upstream_pressure_bar: 24.0,
        required_lower_bar: 26.0,
        supply_gap_bar: 2.0,
      },
    ];

    await store.runSinkCapacity();

    expect(apiSpies.runNovaCapacity).toHaveBeenCalledWith({
      scenario_id: 'nomination_mild_618',
      sink_ids: ['sink_42'],
    });
  });

  it('runSinkCapacity warns and skips API when no deficit sinks and feasible', async () => {
    const store = useSimulateStore();
    store.activeScenarioId = 'nomination_mild_618';
    store.novaVerdict = { feasible: true, deficit_sinks: [], cause: 'PressureReachability' };

    await store.runSinkCapacity();

    expect(apiSpies.runNovaCapacity).not.toHaveBeenCalled();
    expect(notifySpy).toHaveBeenCalledWith(
      expect.objectContaining({ type: 'warning' }),
    );
  });

  it('runSinkCapacity sets capacityError when no scenario is active', async () => {
    const store = useSimulateStore();
    store.activeScenarioId = null;
    await store.runSinkCapacity();
    expect(apiSpies.runNovaCapacity).not.toHaveBeenCalled();
    expect(store.capacityError).not.toBeNull();
  });

  it('resetSimulation clears activeScenarioId, lastRunScenarioId and sinkCapacity', () => {
    const store = useSimulateStore();
    store.activeScenarioId = 'nomination_mild_618';
    store.lastRunScenarioId = 'nomination_mild_618';
    store.sinkCapacity = [
      {
        sink_id: 'sink_88',
        nominal_q_m3s: 12.5,
        max_feasible_q_m3s: 0,
        feasible_fraction: 0,
        pressure_lower_bar: 26,
        pressure_at_max_bar: 2.6,
        pressure_shortfall_bar: 23.4,
        residual_at_max_m3s: 1,
        bisection_steps: 6,
        feasible_at_nominal: false,
      },
    ];
    store.resetSimulation();
    expect(store.activeScenarioId).toBeNull();
    expect(store.lastRunScenarioId).toBeNull();
    expect(store.sinkCapacity).toEqual([]);
  });

  it('resetSimulation clears lastRunParams so rerun is unavailable', async () => {
    const store = useSimulateStore();
    await store.runSimulation({ N1: -1 });
    expect(store.hasLastRun).toBe(true);
    store.resetSimulation();
    expect(store.hasLastRun).toBe(false);
    expect(store.lastInputDemands()).toBeUndefined();
    expect(store.lastRunOptions()).toBeUndefined();
  });

  it('startValidation sends the active nomination and shared demand overrides', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    store.demandOverrides = { sink_88: -2.5 };

    await store.startValidation();

    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.demands).toEqual({ sink_88: -2.5 });
    expect(payload.options.scenario_id).toBe('nomination_mild_618');
    expect(payload.options.gas_composition.ch4).toBe(0.97);
  });

  it('validateNomination switches nomination and drops the previous session reduction', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_pointe');
    store.demandOverrides = { exit01: -2 };

    await store.validateNomination('nomination_jour');

    expect(nominationStore.activeId).toBe('nomination_jour');
    expect(store.demandOverrides).toEqual({});
    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.options.scenario_id).toBe('nomination_jour');
    expect(payload.demands).toBeUndefined();
  });

  it('validateNomination keeps session reductions when re-validating the same nomination', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_pointe');
    store.demandOverrides = { exit01: -2 };

    await store.validateNomination('nomination_pointe');

    expect(store.demandOverrides).toEqual({ exit01: -2 });
    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.demands).toEqual({ exit01: -2 });
  });

  it('records one session verdict per nomination and forgets them on reset', async () => {
    const store = useSimulateStore();

    await store.hydrateFromNovaRun('run-wp-1');

    expect(store.sessionVerdicts).toEqual({
      nom: expect.objectContaining({ feasible: true, deficitSinks: [], runId: 'run-wp-1' }),
    });
    expect(store.sessionVerdictFor('nom')?.feasible).toBe(true);
    expect(store.sessionVerdictFor('inconnue')).toBeNull();
    expect(store.sessionVerdictFor(null)).toBeNull();

    store.resetSimulation();
    expect(store.sessionVerdicts).toEqual({});
  });

  it('applySinkReduction writes the shared override then re-validates', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    store.demandOverrides = { sink_125: -1 };
    await store.runSimulation({ sink_125: -1 }, { scenario_id: 'nomination_mild_618' });
    store.loading = false;
    wsSpies.startSimulation.mockClear();

    await store.applySinkReduction('sink_88', 3.2);

    expect(store.demandOverrides.sink_88).toBe(-3.2);
    expect(store.demandOverrides.sink_125).toBe(-1);
    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.demands).toEqual({ sink_125: -1, sink_88: -3.2 });
    expect(payload.options.scenario_id).toBe('nomination_mild_618');
  });

  it('applyAllCapacityReductions reduces every infeasible sink then re-validates', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    store.sinkCapacity = [
      {
        sink_id: 'sink_88',
        nominal_q_m3s: 12.5,
        max_feasible_q_m3s: 0,
        feasible_fraction: 0,
        pressure_lower_bar: 26,
        pressure_at_max_bar: 2.6,
        pressure_shortfall_bar: 23.4,
        residual_at_max_m3s: 1,
        bisection_steps: 6,
        feasible_at_nominal: false,
      },
      {
        sink_id: 'sink_125',
        nominal_q_m3s: 4,
        max_feasible_q_m3s: 4,
        feasible_fraction: 1,
        pressure_lower_bar: 41,
        pressure_at_max_bar: 63,
        pressure_shortfall_bar: 0,
        residual_at_max_m3s: 0,
        bisection_steps: 6,
        feasible_at_nominal: true,
      },
      {
        sink_id: 'sink_shut',
        nominal_q_m3s: 0,
        max_feasible_q_m3s: 0,
        feasible_fraction: 0,
        pressure_lower_bar: 26,
        pressure_at_max_bar: 26,
        pressure_shortfall_bar: 0,
        residual_at_max_m3s: 0,
        bisection_steps: 0,
        feasible_at_nominal: true,
      },
    ];

    await store.applyAllCapacityReductions();

    expect(store.demandOverrides.sink_88).toBe(0);
    expect(store.demandOverrides.sink_125).toBeUndefined();
    expect(store.demandOverrides.sink_shut).toBeUndefined();
    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.demands).toEqual({ sink_88: 0 });
  });

  it('applySinkReduction keeps an explicit zero shutoff', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    await store.applySinkReduction('sink_88', 0);
    expect(store.demandOverrides.sink_88).toBe(0);
    expect(Object.prototype.hasOwnProperty.call(store.demandOverrides, 'sink_88')).toBe(true);
    const payload = wsSpies.startSimulation.mock.calls[0]?.[0];
    expect(payload.demands).toEqual({ sink_88: 0 });
  });

  it('startValidation is a no-op while a run is already loading', async () => {
    const store = useSimulateStore();
    store.loading = true;
    store.demandOverrides = { sink_88: -1 };
    await store.startValidation();
    expect(wsSpies.startSimulation).not.toHaveBeenCalled();
  });

  it('startValidation is a no-op without an active nomination', async () => {
    const store = useSimulateStore();
    await store.startValidation();
    expect(wsSpies.startSimulation).not.toHaveBeenCalled();
    expect(notifySpy).toHaveBeenCalledWith(
      expect.objectContaining({ message: 'Sélectionnez une nomination à valider.' }),
    );
  });

  it('applySessionSinkReduction halves a known override then re-validates', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    store.demandOverrides = { sink_88: -10 };
    await store.runSimulation({ sink_88: -10 }, { scenario_id: 'nomination_mild_618' });
    store.loading = false;
    wsSpies.startSimulation.mockClear();

    await store.applySessionSinkReduction('sink_88');

    expect(store.demandOverrides.sink_88).toBe(-5);
    expect(store.hasSessionDemandOverrides).toBe(true);
    expect(store.inputDirty).toBe(false);
    expect(wsSpies.startSimulation).toHaveBeenCalled();
  });

  it('applySessionSinkReduction halves adjusted demand when no override was sent', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    await store.runSimulation(undefined, { scenario_id: 'nomination_mild_618' });
    store.loading = false;
    store.adjustedDemands = { sink_88: -8 };
    wsSpies.startSimulation.mockClear();

    await store.applySessionSinkReduction('sink_88');

    expect(store.demandOverrides.sink_88).toBe(-4);
    expect(wsSpies.startSimulation).toHaveBeenCalled();
  });

  it('scenarioDirty is false before the first run even with a nomination selected', () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    expect(store.scenarioDirty).toBe(false);
  });

  it('scenarioDirty becomes true when the nomination changes after a run', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    await store.runSimulation(undefined, { scenario_id: 'nomination_mild_618' });
    store.loading = false;
    store.status = 'converged';
    expect(store.scenarioDirty).toBe(false);
    nominationStore.selectById('other_scn');
    expect(store.scenarioDirty).toBe(true);
    expect(store.scenarioStale).toBe(true);
    expect(store.nominationChangedSinceLastRun).toBe(true);
  });

  it('scenarioStale is true before the first run when a nomination is selected', () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    expect(store.scenarioDirty).toBe(false);
    expect(store.scenarioStale).toBe(true);
  });

  it('lastInputDemands preserves an explicit zero shutoff', async () => {
    const store = useSimulateStore();
    await store.runSimulation({ sink_88: 0 }, { scenario_id: 'nomination_mild_618' });
    expect(store.lastInputDemands()).toEqual({ sink_88: 0 });
  });

  it('applySinkReduction keeps the capacity table for the same nomination', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();
    nominationStore.selectById('nomination_mild_618');
    await store.runSimulation(undefined, { scenario_id: 'nomination_mild_618' });
    store.loading = false;
    store.sinkCapacity = [
      {
        sink_id: 'sink_88',
        nominal_q_m3s: 12.5,
        max_feasible_q_m3s: 0,
        feasible_fraction: 0,
        pressure_lower_bar: 26,
        pressure_at_max_bar: 2.6,
        pressure_shortfall_bar: 23.4,
        residual_at_max_m3s: 1,
        bisection_steps: 6,
        feasible_at_nominal: false,
      },
    ];

    await store.applySinkReduction('sink_88', 0);

    expect(store.sinkCapacity).toHaveLength(1);
    expect(store.sinkCapacity[0]?.sink_id).toBe('sink_88');
  });

  it('runSimulation clears the capacity table when the nomination changes', async () => {
    const store = useSimulateStore();
    await store.runSimulation(undefined, { scenario_id: 'nomination_mild_618' });
    store.loading = false;
    store.sinkCapacity = [
      {
        sink_id: 'sink_88',
        nominal_q_m3s: 12.5,
        max_feasible_q_m3s: 0,
        feasible_fraction: 0,
        pressure_lower_bar: 26,
        pressure_at_max_bar: 2.6,
        pressure_shortfall_bar: 23.4,
        residual_at_max_m3s: 1,
        bisection_steps: 6,
        feasible_at_nominal: false,
      },
    ];

    await store.runSimulation(undefined, { scenario_id: 'other_scn' });

    expect(store.sinkCapacity).toEqual([]);
  });

  it('hydrates the map from a nova run without starting a websocket', async () => {
    const store = useSimulateStore();
    const nominationStore = useNominationStore();

    await store.hydrateFromNovaRun('run-wp-1');

    expect(apiSpies.applyNovaRun).toHaveBeenCalledWith('run-wp-1');
    expect(networkStoreMock.fetchNetwork).toHaveBeenCalledTimes(1);
    expect(wsSpies.startSimulation).not.toHaveBeenCalled();
    expect(store.currentRunId).toBe('run-wp-1');
    expect(store.status).toBe('converged');
    expect(store.result?.pressures.exit01).toBe(40);
    expect(store.novaVerdict?.solver_signature).toBe('IpoptEscalation');
    expect(nominationStore.activeId).toBe('nom');
    expect(store.lastRunScenarioId).toBe('nom');
  });
});
