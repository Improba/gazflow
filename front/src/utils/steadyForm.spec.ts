import { describe, expect, it } from 'vitest';
import { steadyRequest, applyStationChoices } from './steadyForm';

const request = (conditions = '{}', options = '', flows: { node: string; flow: number | null }[] = []) =>
  steadyRequest('réseau', 'amont', 60, 'gaz_h', conditions, options, flows);
const closure = { temperature_k: 288.15, mole_fractions: { CH4: 1 }, eos: { model: 'gerg2008' } };

describe('formulaire stationnaire', () => {
  it('assemble le préréglage, les conditions JSON et les débits massiques signés', () => {
    const conditions = {
      pressure_pa_abs: { auxiliaire: 55e5 },
      mass_injection_kg_s: { injection: 2 },
      stations: {
        arrêt: { command: 'stopped' },
        compression: {
          command: 'simplified',
          configuration_id: 'groupe',
          setpoint: { quantity: 'pressure_ratio', value: 1.15 },
          model: { kind: 'free' },
        },
      },
      regulation: { déviation: { command: 'directed_bypass', direction: 'backward' }, fermeture: { command: 'forced_closed' } },
      closed_elements: ['arrêt', 'fermeture'],
      bypass_directions: { compression: 'forward' },
    };
    expect(request(JSON.stringify(conditions), '', [
      { node: 'livraison', flow: -2 },
      { node: 'injection', flow: 2 },
      { node: 'réserve', flow: 0 },
    ])).toEqual({
      network_id: 'réseau', preset: 'gaz_h',
      conditions: {
        ...conditions,
        pressure_pa_abs: { auxiliaire: 55e5, amont: 60e5 },
        mass_injection_kg_s: { injection: 2, livraison: -2, réserve: 0 },
      },
    });
  });

  it('conserve les options explicites et les débits normaux à leurs références', () => {
    const quality = {
      combustion_temperature: 'c15', metering_temperature: 'c15', max_iterations: 80,
      damping: 0.85, mole_fraction_tolerance: 1e-10,
    };
    const options = { model_options: { quality: true }, solver_options: {}, closure: { ...closure, quality } };
    const normal = { sortie: { value: -1, reference: { pressure_pa: 101325, temperature_k: 273.15 } } };
    expect(request(JSON.stringify({ normal_volume_flow: normal }), JSON.stringify(options))).toMatchObject({
      ...options,
      conditions: { normal_volume_flow: normal, pressure_pa_abs: { amont: 60e5 } },
    });
    expect(request('{}', '{"preset":"g20_nominal"}')).toHaveProperty('preset', 'g20_nominal');
    expect(() => request(JSON.stringify({ normal_volume_flow: normal }))).toThrow('qualité du gaz');
  });

  it.each(['isothermal', 'isentropic', 'thermal_relaxation'])('conserve le stockage %s et le couplage explicites', pipe_storage => {
    const options = { model_options: { pipe_storage }, solver_options: { composition_coupling: 'lagged' }, closure };
    expect(request('{}', JSON.stringify(options))).toMatchObject(options);
  });

  it.each(['null', '[]', '"texte"', '{'])('refuse une saisie hors objet JSON (%s)', invalid => {
    expect(() => request(invalid)).toThrow('objet JSON');
    expect(() => request('{}', invalid)).toThrow('objet JSON');
  });

  it('désigne les champs inconnus et refuse un mélange entre préréglage et options', () => {
    expect(() => request('{"station":{}}')).toThrow('station');
    expect(() => request('{}', '{"preset":"gaz_h","closure":{}}')).toThrow('préréglage ou un modèle');
    expect(() => request('{}', '{"model_options":{}}')).toThrow('model_options, solver_options et closure');
    expect(() => request('{}', JSON.stringify({
      model_options: {}, solver_options: { step_control: { min_second: 2 } }, closure,
    }))).toThrow('min_second');
    expect(() => request('{}', JSON.stringify({
      model_options: { eos: 'ideal_gas' }, solver_options: {}, closure,
    }))).toThrow('même équation d’état');
    expect(() => request('{}', JSON.stringify({
      model_options: { quality: true }, solver_options: {}, closure,
    }))).toThrow('closure.quality');
  });

  it('refuse une pression invalide et les valeurs non finies dans les deux éditeurs', () => {
    expect(() => steadyRequest('réseau', 'amont', Number.MAX_VALUE, 'gaz_h', '{}', '')).toThrow('pression absolue');
    expect(() => request('{"mass_injection_kg_s":{"sortie":1e500}}')).toThrow('valeur finie');
    expect(() => request('{}', '{"model_options":{"param":1e500}}')).toThrow('valeur finie');
    expect(() => request('{"pressure_pa_abs":{"sortie":"5000000"}}')).toThrow('strictement positif');
  });

  it('refuse les conditions contradictoires pour un nœud ou un ouvrage', () => {
    expect(() => request('{"pressure_pa_abs":{"amont":5000000}}')).toThrow('pression du nœud amont diffère');
    expect(() => request('{"pressure_pa_abs":{"amont":6000000}}')).not.toThrow();
    expect(() => request('{}', '', [{ node: 'amont', flow: 0 }])).toThrow('au même nœud');
    expect(() => request('{"mass_injection_kg_s":{"sortie":-2}}', '', [{ node: 'sortie', flow: -1 }])).toThrow('diffère');
    expect(() => request('{"normal_volume_flow":{"amont":{}}}')).toThrow('débit volumique normal');
    expect(() => request('{"closed_elements":["organe"],"stations":{"organe":{"command":"forced_bypass"}}}')).toThrow('contredit');
  });

  it('refuse des lignes de débit incomplètes ou en doublon', () => {
    expect(() => request('{}', '', [{ node: '', flow: -1 }])).toThrow('Choisir un nœud');
    expect(() => request('{}', '', [{ node: 'sortie', flow: null }])).toThrow('fini');
    expect(() => request('{}', '', [{ node: 'sortie', flow: Infinity }])).toThrow('fini');
    expect(() => request('{}', '', [{ node: 'sortie', flow: -1 }, { node: 'sortie', flow: -1 }])).toThrow('plusieurs lignes');
  });
});

describe('pilotage des stations', () => {
  it('ne force aucune dérivation sans choix explicite', () => {
    expect(() => applyStationChoices(request(), ['C'], new Map())).toThrow('station C');
    const settings = new Map([['C', 'forced_bypass']] as const);
    expect(applyStationChoices(request(), ['C'], settings).conditions.stations)
      .toEqual({ C: { command: 'forced_bypass' } });
    expect(() => applyStationChoices(request('{"closed_elements":["C"]}'), ['C'], settings)).toThrow('différentes');
    const advanced = request('{"stations":{"C":{"command":"stopped"}}}');
    expect(() => applyStationChoices(advanced, ['C'], settings)).toThrow('différentes');
    expect(applyStationChoices(advanced, ['C'], new Map()).conditions.stations?.C.command).toBe('stopped');
  });
});
