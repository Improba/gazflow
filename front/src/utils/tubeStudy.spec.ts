import { describe, expect, it } from 'vitest';
import type { TubeReport } from 'src/services/apiV2';
import { observationsFor, measuredTube, nitrogenTube, checkTube, prepareTube } from './tubeStudy';

const sample = prepareTube(nitrogenTube());
describe('détente en tube fermé', () => {
  it('conserve les positions, les unités et le sens des abscisses', () => {
    expect(sample).toEqual({length_m:123.308, opening_m:61.654, pressure_pa_abs:5130000, diameter_m:0.0408,
      temperature_k:283.15, back_pressure_pa_abs:100000, sensors_m:[0,30.827,77.0675,123.308]});
    expect(prepareTube({...nitrogenTube(), positions:'97,4;0; 31.52'}).sensors_m).toEqual([97.4,0,31.52]);
  });
  it('ne montre les lectures expérimentales que pour leur géométrie et leur ordre exacts', () => {
    const q = prepareTube(measuredTube());
    const data = observationsFor(q);
    expect(data?.taps[2].steel_drops_bar).toHaveLength(51);
    expect(data?.taps[2].steel_drops_bar[50]).toBeCloseTo(20.82, 2);
    expect(data?.taps.map(t => [t.name,t.drops_bar.length])).toEqual([['PT201',51],['PT212',51],['PT215',51],['PT216',51]]);
    expect(observationsFor({...q, sensors_m:[...q.sensors_m].reverse()})).toBeUndefined();
    expect(observationsFor({...q, diameter_m:0.04})).toBeUndefined();
    expect(observationsFor({...q, temperature_k:300})).toBeUndefined();
    expect(observationsFor(sample)).toBeUndefined();
  });
  it.each([{positions:'0;0'}, {positions:'8; '}, {positions:'61,654'}, {positions:'124'},
    {positions:'1;2;3;4;5;6;7;8;9'}, {positions:'-1'}, {positions:' '}, {opening:123.308},
    {opening:0}, {back:15}, {temperature:null}, {initial:1e308}, {diameter:0}])('refuse la saisie %o', patch => {
    expect(() => prepareTube({...nitrogenTube(), ...patch})).toThrow();
  });
  it('rejette un rapport partiel, mal daté ou produit pour une autre étude', () => {
    const request = {...sample, length_m:500, sensors_m:[500]};
    const flow = 9.167726530173331, horizon = 0.3105978993447478;
    const series = (): TubeReport => ({
      method:'isolated_tube_first_return/v1', horizon_s:horizon, sound_speed_m_s:343.0097635069584,
      lip_pressure_pa_abs:1431688.8503086423, initial_mass_kg:9.840879136646608 * 500 / 123.308,
      mass_flow_per_lip_kg_s:flow, sensors:[{position_m:500, arrival_s:438.346 / 343.0097635069584,
        reflection_s:438.346 / 343.0097635069584}],
      samples:Array.from({length:121}, (_,i) => ({
        time_s:i*horizon/120, discharged_mass_kg:2*flow*i*horizon/120, pressures_pa_abs:[5130000],
      })),
    });
    checkTube(series(), request);
    const bad = series();
    bad.samples[40].pressures_pa_abs[0] = NaN;
    expect(() => checkTube(bad, request)).toThrow();
    bad.samples[40].pressures_pa_abs[0] = 4e6;
    expect(() => checkTube(bad, request)).toThrow();
    for (const patch of [{samples:[]}, {sensors:[]}, {initial_mass_kg:2}, {horizon_s:20}]) {
      expect(() => checkTube({...series(), ...patch}, request)).toThrow();
    }
  });
});
