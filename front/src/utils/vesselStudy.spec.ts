import { describe, expect, it } from 'vitest';
import type { VesselRun } from 'src/services/apiV2';
import { airVessel, checkVessel, prepareVessel } from './vesselStudy';

const sample = prepareVessel(airVessel());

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
    const mass = sample.volume_m3 * sample.pressure_pa_abs / (sample.temperature_k * sample.gas_constant_j_kg_k);
    const series = () => ({
      target_s: null, sonic_end_s: null, equalization_s: null,
      samples: Array.from({length:121}, (_, i) => ({
        time_s: sample.duration_s * i / 120, temperature_k: sample.temperature_k,
        pressure_pa_abs: sample.pressure_pa_abs, mass_flow_kg_s: 0, discharged_mass_kg: 0, wall_heat_j: 0,
      })),
    });
    const data: VesselRun = {method:'isolated_vessel_comparison/v1', initial_mass_kg:mass,
      adiabatic:series(), isothermal:series()};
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
});
