import { describe, expect, it } from 'vitest';
import type { VesselRun, VesselSeries } from 'src/services/apiV2';
import { airVessel, checkVessel, prepareVessel } from './vesselStudy';

const sample = prepareVessel(airVessel());
const massFromState = (pressure: number, temperature: number) =>
  pressure * sample.volume_m3 / (temperature * sample.gas_constant_j_kg_k);
const mass = massFromState(sample.pressure_pa_abs, sample.temperature_k);

const series = (): VesselSeries => ({
  target_s: null, sonic_end_s: null, equalization_s: null,
  samples: Array.from({length: 121}, (_, i) => ({
    time_s: sample.duration_s * i / 120, temperature_k: sample.temperature_k,
    pressure_pa_abs: sample.pressure_pa_abs, mass_flow_kg_s: 0, discharged_mass_kg: 0, wall_heat_j: 0,
  })),
});

const comparison = (): VesselRun => ({
  method: 'isolated_vessel_comparison/v1', initial_mass_kg: mass,
  adiabatic: series(), isothermal: series(),
});

const finiteSeries = (): VesselSeries => {
  const pressureDrop = sample.pressure_pa_abs - sample.back_pressure_pa_abs;
  return {
    target_s: sample.duration_s * (sample.pressure_pa_abs - sample.target_pa_abs) / pressureDrop,
    sonic_end_s: null, equalization_s: null,
    samples: Array.from({length: 121}, (_, i) => {
      const progress = i / 120;
      const pressure = sample.back_pressure_pa_abs + (1 - progress) * pressureDrop;
      const temperature = sample.temperature_k - 200 * progress * (1 - progress);
      return {
        time_s: sample.duration_s * progress, pressure_pa_abs: pressure, temperature_k: temperature,
        mass_flow_kg_s: 0.05 * (1 - progress), discharged_mass_kg: mass - massFromState(pressure, temperature),
        wall_heat_j: 20 * i,
      };
    }),
  };
};

describe('décharge de cuve', () => {
  it('convertit la fiche en unités SI, y compris le diamètre effectif', () => {
    expect(sample).toEqual({ volume_m3: 0.05, area_m2: 0.000019634954084936207,
      gas_constant_j_kg_k: 287.053, gamma: 1.4, pressure_pa_abs: 1e6,
      temperature_k: 298.15, back_pressure_pa_abs: 101325, target_pa_abs: 150000, duration_s: 45 });
  });

  it.each([{target: 10}, {target: 1}, {back: 5}, {duration: 5000}, {gamma: 1.05},
    {gas: ''}, {temperature: null}, {initial: 1e308}, {diameter: 0}])('refuse la saisie %o', patch => {
    expect(() => prepareVessel({...airVessel(), ...patch})).toThrow();
  });

  it('refuse les résultats incomplets ou associés à une autre pression cible', () => {
    const data = comparison();
    checkVessel(data, sample);
    data.adiabatic.target_s = 9;
    expect(() => checkVessel(data, sample)).toThrow();
    data.adiabatic.target_s = null;
    data.isothermal.samples[3].discharged_mass_kg = 1;
    expect(() => checkVessel(data, sample)).toThrow();
    data.isothermal = series();
    data.adiabatic.samples.pop();
    expect(() => checkVessel(data, sample)).toThrow();
  });

  it('n’envoie UA en W/K que si l’échange fini est activé', () => {
    const draft = {...airVessel(), wallConductance: '12.5'};
    expect(prepareVessel(draft)).toEqual(sample);
    expect(prepareVessel({...draft, finiteExchange: true})).toEqual({...sample, wall_conductance_w_k: 12.5});
  });

  it.each([null, '', 0, -0.5, Infinity, 'abc'])('refuse une conductance invalide %s', wallConductance => {
    expect(() => prepareVessel({...airVessel(), finiteExchange: true, wallConductance})).toThrow(/conductance/);
  });

  it('accepte le réchauffement et un débit nul à la précision du calcul', () => {
    checkVessel({...comparison(), finite_exchange: finiteSeries()}, {...sample, wall_conductance_w_k: 40});
  });

  it('exige la troisième chronique seulement si l’échange fini est demandé', () => {
    expect(() => checkVessel(comparison(), {...sample, wall_conductance_w_k: 40})).toThrow();
    expect(() => checkVessel({...comparison(), finite_exchange: finiteSeries()}, sample)).toThrow();
  });

  it('refuse une chronique à échange fini avec un équilibre daté, une chaleur décroissante ou une grille incomplète', () => {
    const request = {...sample, wall_conductance_w_k: 40};
    const finite = finiteSeries();
    const data = {...comparison(), finite_exchange: finite};
    finite.equalization_s = 45;
    expect(() => checkVessel(data, request)).toThrow();
    finite.equalization_s = null;
    finite.samples[1].wall_heat_j = 60;
    expect(() => checkVessel(data, request)).toThrow();
    finite.samples[1].wall_heat_j = 20;
    finite.samples.pop();
    expect(() => checkVessel(data, request)).toThrow();
  });
});
