import type { VesselRun, VesselSeries, VesselStudy } from 'src/services/apiV2';

export const vesselFields = [
  ['volume', 'Volume de la cuve', 'L'], ['diameter', 'Diamètre effectif', 'mm'],
  ['temperature', 'Température du gaz en cuve', 'K'], ['initial', 'Pression initiale de cuve', 'bar abs'],
  ['back', 'Contre-pression à la tuyère', 'bar abs'], ['target', 'Pression cible de cuve', 'bar abs'],
  ['duration', 'Durée de décharge', 's'], ['gas', 'Constante spécifique R', 'J/(kg·K)'], ['gamma', 'Rapport γ = cp/cv', ''],
] as const;
type Key = typeof vesselFields[number][0];
export type VesselDraft = Record<Key, number | string | null> & {
  finiteExchange: boolean;
  wallConductance: number | string | null;
};

export const airVessel = (): VesselDraft => ({
  volume: 50, diameter: 5, temperature: 298.15, initial: 10, back: 1.01325, target: 1.5,
  duration: 45, gas: 287.053, gamma: 1.4,
  finiteExchange: false, wallConductance: null,
});

export function prepareVessel(d: VesselDraft): VesselStudy {
  const values = {} as Record<Key, number>;
  for (const [k, label] of vesselFields) {
    const n = Number(d[k]);
    if (!Number.isFinite(n) || n <= 0) throw new Error(`Champ « ${label} » à renseigner avec une valeur positive.`);
    values[k] = n;
  }
  const { volume, diameter, temperature, initial, back, target, duration, gas, gamma } = values;
  if (gamma < 1.1 || gamma > 5 / 3) throw new Error('Choisir un rapport γ entre 1,1 et 5/3.');
  const request: VesselStudy = {
    volume_m3: volume / 1000, area_m2: Math.PI * (diameter / 2000) ** 2,
    pressure_pa_abs: initial * 1e5, temperature_k: temperature, gas_constant_j_kg_k: gas, gamma,
    back_pressure_pa_abs: back * 1e5, target_pa_abs: target * 1e5, duration_s: duration,
  };
  if (Object.values(request).some(v => !Number.isFinite(v) || v <= 0)) throw new Error('Conversion en unités SI hors plage.');
  if (request.target_pa_abs <= request.back_pressure_pa_abs || request.target_pa_abs >= request.pressure_pa_abs) {
    throw new Error('La cible doit être strictement comprise entre la contre-pression et la pression initiale.');
  }
  const scale = request.volume_m3 / (request.area_m2 * Math.sqrt(gamma * gas * temperature));
  if (!Number.isFinite(scale) || duration / scale > 64) throw new Error('Durée trop grande pour cette section et ce volume. Réduire la durée ou vérifier les unités.');
  if (d.finiteExchange) {
    const conductance = Number(d.wallConductance);
    if (!Number.isFinite(conductance) || conductance <= 0) {
      throw new Error('Renseigner une conductance thermique UA strictement positive en W/K.');
    }
    request.wall_conductance_w_k = conductance;
  }
  return request;
}

// A partial series or an event for another request must never be shown as a decision.
export function checkVessel(result: VesselRun, request: VesselStudy) {
  function reject(): never { throw new Error('Résultat de cuve incomplet ou incohérent. Vérifier la réponse du moteur.'); }
  const near = (a: number, b: number) => Number.isFinite(a) && Math.abs(a - b) <= 1e-9 * Math.max(Math.abs(b), 1e-15);
  const initial = request.pressure_pa_abs * request.volume_m3 / (request.gas_constant_j_kg_k * request.temperature_k);
  if (result?.method !== 'isolated_vessel_comparison/v1' || !near(result.initial_mass_kg, initial)) reject();
  function check(series: VesselSeries, mode: 'adiabatic' | 'isothermal' | 'finite') {
    if (!Array.isArray(series?.samples) || series.samples.length !== 121) reject();
    const events = [series.target_s, series.sonic_end_s, series.equalization_s];
    if (events.some(t => t !== null && (!Number.isFinite(t) || t < 0 || t > request.duration_s))) reject();
    const finite = mode === 'finite';
    if (finite && series.equalization_s !== null) reject();
    let previousPressure = request.pressure_pa_abs;
    let previousHeat = 0;
    let previousDischarged = 0;
    for (const [i, s] of series.samples.entries()) {
      if (!s || !near(s.time_s, request.duration_s * (i / 120)) || !Number.isFinite(s.pressure_pa_abs)
          || s.pressure_pa_abs < request.back_pressure_pa_abs
          || (s.pressure_pa_abs > previousPressure && (!finite || !near(s.pressure_pa_abs, previousPressure)))
          || (!i && s.pressure_pa_abs !== request.pressure_pa_abs)
          || !Number.isFinite(s.temperature_k) || s.temperature_k <= 0
          || !Number.isFinite(s.mass_flow_kg_s) || s.mass_flow_kg_s < 0
          || !Number.isFinite(s.discharged_mass_kg) || s.discharged_mass_kg < 0
          || !Number.isFinite(s.wall_heat_j) || s.wall_heat_j < 0) reject();
      const m = s.pressure_pa_abs * request.volume_m3 / (request.gas_constant_j_kg_k * s.temperature_k);
      if (!near(m + s.discharged_mass_kg, initial)) reject();
      if (mode === 'adiabatic' && s.wall_heat_j !== 0) reject();
      if (mode === 'isothermal' && s.temperature_k !== request.temperature_k) reject();
      if (finite && ((!i && (s.temperature_k !== request.temperature_k || s.wall_heat_j !== 0 || s.discharged_mass_kg !== 0))
          || (s.temperature_k > request.temperature_k && !near(s.temperature_k, request.temperature_k))
          || s.wall_heat_j < previousHeat
          || (s.discharged_mass_kg < previousDischarged && !near(s.discharged_mass_kg, previousDischarged)))) reject();
      if ((s.pressure_pa_abs <= request.target_pa_abs) !== (series.target_s !== null && s.time_s >= series.target_s)) reject();
      previousPressure = s.pressure_pa_abs;
      previousHeat = s.wall_heat_j;
      previousDischarged = s.discharged_mass_kg;
    }
  }
  check(result.adiabatic, 'adiabatic');
  check(result.isothermal, 'isothermal');
  if (request.wall_conductance_w_k === undefined) {
    if (result.finite_exchange !== undefined) reject();
  } else {
    const exchange = result.finite_exchange;
    if (!exchange) return reject();
    check(exchange, 'finite');
  }
}
