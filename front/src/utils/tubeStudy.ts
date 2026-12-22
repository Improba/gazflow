import type { TubeReport, TubeStudy } from 'src/services/apiV2';

import readings from 'src/fixtures/nitrogen11.json';

export const tubeFields = [
  ['length', 'Longueur du tube', 'm'], ['opening', 'Coupure depuis le fond gauche', 'm'],
  ['diameter', 'Diamètre intérieur du tube', 'mm'], ['temperature', 'Température initiale de l’azote', 'K'],
  ['initial', 'Pression de départ du tube', 'bar abs'], ['back', 'Pression extérieure', 'bar abs'],
] as const;
type Key = typeof tubeFields[number][0];
type Draft = Record<Key, number | string | null> & { positions: string };
export const nitrogenTube = (): Draft => ({
  length: 123.308, opening: 61.654, diameter: 40.8, initial: 51.3,
  back: 1, temperature: 283.15, positions: '0 ; 30,827 ; 77,0675 ; 123,308',
});

// Shift the decimal exponent once, avoiding a second rounding for e.g. 40.8 mm.
function toMetres(mm: number) {
  const [base, exponent = '0'] = String(mm).split('e');
  return Number(base + 'e' + (Number(exponent) - 3));
}
export const measuredTube = (): Draft => ({
  ...nitrogenTube(), positions: readings.taps.map(tap => String(tap.position_m).replace('.', ',')).join(' ; '),
});
export function observationsFor(q: TubeStudy) {
  const fixed = prepareTube(measuredTube());
  if (q.length_m === fixed.length_m && q.opening_m === fixed.opening_m &&
    q.pressure_pa_abs === fixed.pressure_pa_abs && q.temperature_k === fixed.temperature_k &&
    q.diameter_m === fixed.diameter_m && q.back_pressure_pa_abs === fixed.back_pressure_pa_abs &&
    q.sensors_m.length === fixed.sensors_m.length && fixed.sensors_m.every((x,j) => x === q.sensors_m[j])) {
    return readings;
  }
}

export function prepareTube(d: Draft): TubeStudy {
  const values = {} as Record<Key, number>;
  for (const [k, label] of tubeFields) {
    const n = Number(d[k]);
    if (!Number.isFinite(n) || n <= 0) throw new Error('Valeur positive requise pour « ' + label + ' ».');
    values[k] = n;
  }
  const { length, opening, diameter, temperature, initial, back } = values;
  if (opening >= length) throw new Error('Placer la coupure strictement entre les deux fonds.');
  if (back >= initial * (5 / 6) ** 7) throw new Error('Pression extérieure trop élevée pour une détente sonique sur ce banc.');
  const sensors = d.positions.split(';').map(part => {
    const text = part.trim().replace(',', '.');
    return /^(?:\d+(?:\.\d*)?|\.\d+)$/.test(text) ? Number(text) : NaN;
  });
  if (sensors.length > 8 || new Set(sensors).size !== sensors.length ||
      sensors.some(x => !Number.isFinite(x) || x < 0 || x > length || x === opening)) {
    throw new Error('Saisir 1 à 8 positions distinctes sur le tube, hors coupure, séparées par un point-virgule.');
  }
  if (![toMetres(diameter), initial * 1e5, back * 1e5].every(n => Number.isFinite(n) && n > 0)) {
    throw new Error('Conversion hors plage. Vérifier les unités du tube.');
  }
  return { length_m: length, opening_m: opening, diameter_m: toMetres(diameter),
    temperature_k: temperature, pressure_pa_abs: initial * 1e5, back_pressure_pa_abs: back * 1e5, sensors_m: sensors };
}

export function checkTube(r: TubeReport, q: TubeStudy) {
  function reject(): never { throw new Error('Série de pression incomplète ou incohérente. Vérifier le calcul de tube.'); }
  const near = (x: number, y: number) => Number.isFinite(x) && Number.isFinite(y) && Math.abs(x - y) <= Math.abs(y) * 1e-9;
  const speed = Math.sqrt(1.4 * (8.31446261815324 / 0.0280134) * q.temperature_k);
  const reach = Math.min(q.opening_m, q.length_m - q.opening_m);
  const density = 1.4 * q.pressure_pa_abs / speed ** 2;
  const area = Math.PI * (q.diameter_m / 2) ** 2;
  const flow = area * density * speed * (5 / 6) ** 6;
  if (r?.method !== 'isolated_tube_first_return/v1' || !near(r.sound_speed_m_s, speed) ||
      !near(r.horizon_s, (6 / 5) ** 3 * reach / speed) || !near(r.mass_flow_per_lip_kg_s, flow) ||
      !near(r.lip_pressure_pa_abs, q.pressure_pa_abs * (5 / 6) ** 7) ||
      !near(r.initial_mass_kg, area * q.length_m * density) ||
      !Array.isArray(r.sensors) || r.sensors.length !== q.sensors_m.length ||
      !Array.isArray(r.samples) || r.samples.length !== 121) reject();
  for (const [j, x] of q.sensors_m.entries()) {
    const sensor = r.sensors[j];
    const side = x < q.opening_m ? q.opening_m : q.length_m - q.opening_m;
    const y = Math.cbrt(sensor?.reflection_s * speed / side);
    if (!sensor || Math.abs(y*y*(6-5*y) - Math.abs(x-q.opening_m)/side) > 1e-8 || !near(sensor.position_m, x) || !near(sensor.arrival_s, Math.abs(x - q.opening_m) / speed) ||
        !(sensor.reflection_s > 0) || !Number.isFinite(sensor.reflection_s) ||
        sensor.reflection_s < (1 - 1e-9) * side / speed ||
        sensor.reflection_s > (1 + 1e-9) * (6 / 5) ** 3 * side / speed) reject();
  }
  for (const [i, s] of r.samples.entries()) {
    if (!s || !near(s.time_s, r.horizon_s * (i / 120)) || !near(s.discharged_mass_kg, 2 * flow * s.time_s) ||
        !Array.isArray(s.pressures_pa_abs) || s.pressures_pa_abs.length !== r.sensors.length) reject();
    for (const [j, p] of s.pressures_pa_abs.entries()) {
      if (!Number.isFinite(p) || p <= 0 || p > q.pressure_pa_abs * (1 + 1e-9)) reject();
      if (s.time_s <= r.sensors[j].arrival_s && !near(p, q.pressure_pa_abs)) reject();
    }
  }
}
