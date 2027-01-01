import { describe, expect, it } from 'vitest';
import { buildTransientRequest } from './transientDraft';
import { applyStudyParameters, lengthForCellCount, readStudyParameters } from './transientStudyParameters';

const study = () => ({
  model_options: { eos: 'ideal_gas', convective_term: true, reference_conditions: { temperature_k: 300, pressure_pa: 1e5 } },
  solver_options: { relative_tolerance: 1e-10, step_control: { adaptive: true, max_seconds: 4, absolute_flow_kg_s: 2e-6 } },
  closure: { temperature_k: 310, mole_fractions: { CH4: .85, H2: .15 }, max_cell_length_m: 25,
    eos: { model: 'ideal_gas', cp_j_kg_k: 2200, specific_gas_constant_j_kg_k: 506 }, velocity_warning_m_s: 17 },
  addendum: { note: 'champ hors saisie guidée' },
});

describe('paramètres guidés du transitoire', () => {
  it('conserve le préréglage par défaut tant que les paramètres n’ont pas été appliqués', () => {
    expect(applyStudyParameters('', {})).toBe('');
    expect(readStudyParameters('')).toMatchObject({ gas: 'gaz_h', equation: 'gerg2008', temperature: 288.15,
      integrator: 'implicit_euler', adaptive: true, minStep: .1, maxStep: 300, stepRatio: 2, cellLength: null });
    const dated = JSON.parse(applyStudyParameters('', { temperature: 319 }));
    expect(dated).toMatchObject({ model_options: {}, solver_options: {},
      closure: { temperature_k: 319, eos: { model: 'gerg2008' }, mole_fractions: { CH4: 96522 / 100001 } } });
    expect(dated).not.toHaveProperty('preset');
    const request = buildTransientRequest({ networkId: 'exemple', pressureNode: 'amont', pressureBar: 30,
      duration: 8, outputCount: null, mode: 'step', points: [], initialJson: '{}', profilesJson: '{}', modelJson: '' });
    expect(request.preset).toBe('gaz_h');
    expect(request).not.toHaveProperty('closure');
  });

  it('transcrit le modèle académique et les 64 mailles sans écraser les autres options', () => {
    const before = study();
    const json = applyStudyParameters(JSON.stringify(before), {
      gas: 'methane_pur', equation: 'ideal_gas', temperature: 320, cp: 1750, gasConstant: 500,
      friction: 'nikuradse', integrator: 'tr_bdf2', adaptive: false, minStep: .0625, maxStep: .125,
      cellLength: lengthForCellCount(1600, 64),
    });
    const after = JSON.parse(json);
    expect(after).toEqual({
      ...before,
      model_options: { ...before.model_options, friction: 'nikuradse' },
      solver_options: { ...before.solver_options, integrator: 'tr_bdf2',
        step_control: { ...before.solver_options.step_control, adaptive: false, min_seconds: .0625, max_seconds: .125 } },
      closure: { ...before.closure, temperature_k: 320, mole_fractions: { CH4: 1 },
        eos: { model: 'ideal_gas', cp_j_kg_k: 1750, specific_gas_constant_j_kg_k: 500 } },
    });
  });

  it('conserve une composition personnalisée pendant une modification du pas', () => {
    const before = study();
    const raw = JSON.stringify(before);
    expect(readStudyParameters(raw).gas).toBe('custom');
    expect(JSON.parse(applyStudyParameters(raw, { maxStep: 7 })).closure).toEqual(before.closure);
  });

  it('conserve les valeurs de composition par défaut lorsque la chronologie charge une recette', () => {
    const result = JSON.parse(applyStudyParameters('', { maxStep: 1 }, true));
    expect(result.model_options.quality).toBe(true);
    expect(result.closure.quality).toBeDefined();
    expect(result.closure.mole_fractions).toEqual({ CH4: 1 });
    expect(readStudyParameters('', true).maxStep).toBe(300);
  });

  it('retire uniquement les paramètres connus devenus incompatibles lors du changement de gaz', () => {
    const base = study();
    const old = { ...base, closure: { ...base.closure, eos: { ...base.closure.eos, future_parameter: 1 } } };
    const result = JSON.parse(applyStudyParameters(JSON.stringify(old), { equation: 'gerg2008', cellLength: null }));
    expect(result.model_options.eos).toBe('gerg2008');
    expect(result.closure.eos).toEqual({ model: 'gerg2008', future_parameter: 1 });
    expect(result.closure).not.toHaveProperty('max_cell_length_m');
    expect(result.closure.mole_fractions).toEqual(base.closure.mole_fractions);
  });

  it('refuse l’écrasement d’un JSON mal formé ou d’un préréglage non affiché', () => {
    expect(() => applyStudyParameters('{', { maxStep: 2 })).toThrow('Corriger le JSON');
    expect(() => applyStudyParameters('{"preset":"h2_20"}', { maxStep: 2 })).toThrow('éditeur JSON');
  });

  it('refuse un gaz parfait sans cp et les pas incohérents', () => {
    expect(() => applyStudyParameters('', { equation: 'ideal_gas' })).toThrow('capacité thermique cp');
    expect(() => applyStudyParameters('', { minStep: .5, maxStep: .125 })).toThrow('pas minimal');
    expect(() => applyStudyParameters('', { stepRatio: .5 })).toThrow('rapport maximal');
  });

  it('reproduit le nombre de mailles demandé avec la règle d’arrondi du moteur', () => {
    for (const count of [1, 49, 64, 128, 256, 511]) {
      expect(Math.ceil(1600 / lengthForCellCount(1600, count))).toBe(count);
    }
    expect(() => lengthForCellCount(1600, 1.5)).toThrow('nombre entier');
  });
});

describe('table de pression optionnelle', () => {
  it('reste désactivée par défaut et peut être retirée sans toucher aux autres réglages', () => {
    const direct = applyStudyParameters('', { gas: 'methane_pur' });
    expect(readStudyParameters(direct).pressureTable).toBe(false);
    const table = applyStudyParameters(direct, { pressureTable: true });
    expect(JSON.parse(table)).toEqual({ ...JSON.parse(direct), gerg_isothermal_table: true });
    expect(readStudyParameters(table).pressureTable).toBe(true);
    expect(JSON.parse(applyStudyParameters(table, { pressureTable: false }))).toEqual(JSON.parse(direct));
    expect(() => applyStudyParameters(table, { equation: 'ideal_gas' })).toThrow(/table GERG/);
  });
  it('refuse la table avec le transport ou une autre loi d’état', () => {
    expect(() => applyStudyParameters('', { pressureTable: true }, true)).toThrow(/table GERG/);
    expect(() => applyStudyParameters(JSON.stringify(study()), { pressureTable: true })).toThrow(/table GERG/);
  });
});

describe('optional transient refinement', () => {
  const request = (modelJson: string, duration = 60) => buildTransientRequest({
    networkId: 'example', pressureNode: 'entry', pressureBar: 30, duration, outputCount: null,
    mode: 'step', points: [], initialJson: '{}', profilesJson: '{}', modelJson,
  });

  it('preserves the original gas preset when only the startup cap changes', () => {
    const settings = { jumpSpan: 10, jumpStep: 5 };
    const custom = applyStudyParameters('{"preset":"g20_nominal"}', settings);
    expect(JSON.parse(custom)).toEqual({ preset: 'g20_nominal', post_jump: { span_s: 10, max_seconds: 5 } });
    expect(request(applyStudyParameters('', settings)).preset).toBe('gaz_h');
  });

  it('passes explicit local caps to batch and stream inputs without changing solver tolerances', () => {
    const base = study();
    const windows = [{ start_s: 0, end_s: 20, max_seconds: 1 }, { start_s: 20, end_s: 60, max_seconds: 2 }];
    const edited = applyStudyParameters(JSON.stringify(base), { jumpSpan: 10, jumpStep: 2, windows }, false, 60);
    expect(request(edited)).toMatchObject({
      post_jump: { span_s: 10, max_seconds: 2 }, step_windows: windows, solver_options: base.solver_options,
    });
    expect(readStudyParameters(edited)).toMatchObject({ jumpSpan: 10, jumpStep: 2, windows });
    expect(JSON.parse(applyStudyParameters(edited, { jumpSpan: null, jumpStep: null, windows: [] }))).toEqual(base);
    expect(() => request(edited, 59)).toThrow('fenêtres');
    expect(() => applyStudyParameters(edited, { maxStep: 1 })).toThrow('saut');
    expect(() => applyStudyParameters(edited, { windows: windows.slice().reverse() })).toThrow('fenêtres');
    expect(() => applyStudyParameters(edited, { jumpStep: null })).toThrow('saut');
    expect(() => request(JSON.stringify({ ...base, step_windows: Array(1025).fill(windows[0]) }))).toThrow('1 024');
  });

  it('preserves protected thresholds and rejects missing quality, invalid subdivisions and horizons', () => {
    const settings = { maxParcels: 80, binWidth: 0.001, outletCount: 1, subdivisions: 10, horizon: 60 };
    expect(() => applyStudyParameters('', settings, false, 60)).toThrow('réduction');
    const material = JSON.parse(applyStudyParameters('', settings, true, 60));
    expect(material.parcel_refinement).toEqual({ outlet_count: 1, subdivisions: 10, horizon_s: 60 });
    material.parcel_reduction.protected_mole_fractions = { H2: [0.02] };
    const raw = JSON.stringify(material);
    const changed = applyStudyParameters(raw, { maxParcels: 100 }, true, 60);
    expect(request(changed).parcel_reduction).toEqual({ ...material.parcel_reduction, max_parcels_per_pipe: 100 });
    for (const bad of [{ subdivisions: 1 }, { outletCount: 0.5 }, { horizon: 61 }, { binWidth: Number.EPSILON }]) {
      expect(() => applyStudyParameters(raw, bad, true, 60)).toThrow('raffinement');
    }
    const global = request(applyStudyParameters(raw, { outletCount: null, horizon: null, subdivisions: null }, true, 60));
    expect(global).not.toHaveProperty('parcel_refinement');
    expect(global.parcel_reduction).toEqual(material.parcel_reduction);
  });
});
