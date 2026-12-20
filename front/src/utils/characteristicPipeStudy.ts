import type { CharacteristicPipeRun, CharacteristicPipeStudy } from 'src/services/apiV2';

type Numeric = number | string | null;

export type CharacteristicPipeDraft = {
  length: Numeric;
  diameter: Numeric;
  roughness: Numeric;
  initialPressure: Numeric;
  temperature: Numeric;
  gasConstant: Numeric;
  source: { time: Numeric; pressure: Numeric }[];
  cells: Numeric;
  duration: Numeric;
  step: Numeric;
  friction: boolean;
  closure: CharacteristicPipeStudy['closure']['kind'];
  closurePressure: Numeric;
  closureTime: Numeric;
  minimumPressure: Numeric;
  profiles: string | null;
};

export const maxPipeSourcePoints = 1024;
const paPerBar = 100_000;

export function exampleCharacteristicPipe(): CharacteristicPipeDraft {
  return {
    length: 1600, diameter: 0.8, roughness: 0.00001,
    initialPressure: 30, temperature: 320, gasConstant: 500,
    source: [
      { time: 2, pressure: 29.999375 }, { time: 4, pressure: 29.9975 },
      { time: 6, pressure: 29.994375 }, { time: 8, pressure: 29.99 },
    ],
    cells: 64, duration: 8, step: 0.125, friction: true, closure: 'below',
    closurePressure: 29.997548828125, closureTime: 6,
    minimumPressure: 29.998, profiles: '4 8',
  };
}

function positive(value: Numeric, label: string) {
  const parsed = Number(value);
  if (!Number.isFinite(parsed) || parsed <= 0) throw new Error(`${label} doit être strictement positif.`);
  return parsed;
}

function pressure(value: Numeric, label: string) {
  const pressurePa = positive(value, label) * paPerBar;
  if (!Number.isFinite(pressurePa)) throw new Error(`${label} est hors plage.`);
  return pressurePa;
}

export function prepareCharacteristicPipe(draft: CharacteristicPipeDraft) {
  const duration = positive(draft.duration, 'L’horizon');
  const step = positive(draft.step, 'Le pas maximal');
  const cells = positive(draft.cells, 'Le nombre de mailles');
  if (!Number.isInteger(cells) || cells > 4096) throw new Error('Choisir entre 1 et 4 096 mailles entières.');
  if (Math.ceil(duration / step) > Math.min(10_000, Math.floor(2_000_000 / cells))) {
    throw new Error('Le budget de calcul est dépassé. Réduire l’horizon ou le maillage, ou augmenter le pas.');
  }
  const initialPressure = pressure(draft.initialPressure, 'La pression initiale');
  let closure: CharacteristicPipeStudy['closure'];
  if (draft.closure === 'below') {
    const threshold = pressure(draft.closurePressure, 'Le seuil de fermeture');
    if (threshold >= initialPressure) throw new Error('Le seuil de fermeture doit être inférieur à la pression initiale.');
    closure = { kind: 'below', outlet_pa: threshold };
  } else if (draft.closure === 'at') {
    const time = positive(draft.closureTime, 'L’instant de fermeture');
    if (time > duration) throw new Error('L’instant de fermeture dépasse l’horizon.');
    closure = { kind: 'at', time_s: time };
  } else {
    closure = { kind: 'never' };
  }

  if (draft.source.length < 1 || draft.source.length >= maxPipeSourcePoints) {
    throw new Error('Saisir entre 2 et 1 024 points de pression amont, en incluant le départ.');
  }
  const source: CharacteristicPipeStudy['pipe']['source_pa'] = [[0, initialPressure]];
  let previous = 0;
  for (const point of draft.source) {
    const time = positive(point.time, 'L’instant de la consigne');
    if (time <= previous) throw new Error('Les instants des consignes doivent être strictement croissants.');
    source.push([time, pressure(point.pressure, 'La pression de la consigne')]);
    previous = time;
  }
  if (previous < (closure.kind === 'at' ? closure.time_s : duration)) {
    throw new Error('Le profil de pression amont doit couvrir la période précédant la fermeture programmée ou tout l’horizon.');
  }
  const profiles = (draft.profiles ?? '').trim().split(/\s+/).filter(Boolean).map(Number);
  if (profiles.some((time, index) => !Number.isFinite(time) || time <= (profiles[index - 1] ?? 0) || time > duration)) {
    throw new Error('Saisir des instants de profils strictement croissants dans l’horizon.');
  }
  if (profiles.length > 64 || profiles.length * cells > 65_536) {
    throw new Error('Réduire le nombre de profils ou le nombre de mailles.');
  }
  const diameter = positive(draft.diameter, 'Le diamètre');
  const roughness = positive(draft.roughness, 'La rugosité');
  if (roughness >= diameter) throw new Error('La rugosité doit être inférieure au diamètre.');
  const request: CharacteristicPipeStudy = {
    pipe: {
      length_m: positive(draft.length, 'La longueur'), diameter_m: diameter, roughness_m: roughness,
      p0_pa: initialPressure, temperature_k: positive(draft.temperature, 'La température'),
      specific_gas_constant_j_kg_k: positive(draft.gasConstant, 'La constante spécifique du gaz'),
      source_pa: source,
    },
    cells, duration_s: duration, max_step_s: step, friction: draft.friction, closure, profile_times_s: profiles,
  };
  return { request, minimumPa: pressure(draft.minimumPressure, 'La limite basse de pression aval') };
}

export function summarizeCharacteristicPipe(result: CharacteristicPipeRun, request: CharacteristicPipeStudy, minimumPa: number) {
  if (result?.method !== 'isolated_characteristic_pipe/v1' || !Array.isArray(result.samples)
    || !Number.isFinite(result.initial_mass_kg) || result.initial_mass_kg <= 0) {
    throw new Error('Le service a renvoyé un résultat de conduite invalide.');
  }
  let minimum = { timeS: 0, pressurePa: request.pipe.p0_pa };
  let previous = 0;
  let firstBelowS: number | null = request.pipe.p0_pa < minimumPa ? 0 : null;
  let actionOnCalendar = false;
  const closure = request.closure;
  let expectedAction = closure.kind === 'at' ? closure.time_s : null;
  for (const { t, outlet_pa, mass, inlet_pa, flow } of result.samples) {
    if (!Number.isFinite(t) || t <= previous || !Number.isFinite(outlet_pa) || outlet_pa <= 0
      || !Number.isFinite(mass) || mass <= 0 || !Number.isFinite(inlet_pa) || inlet_pa <= 0 || !Number.isFinite(flow)) {
      throw new Error('La série de conduite est incohérente.');
    }
    if (firstBelowS === null && outlet_pa < minimumPa) firstBelowS = t;
    if (outlet_pa < minimum.pressurePa) minimum = { timeS: t, pressurePa: outlet_pa };
    if (expectedAction === null && closure.kind === 'below' && outlet_pa < closure.outlet_pa) expectedAction = t;
    actionOnCalendar ||= t === result.action_s;
    previous = t;
  }
  const final = result.samples.at(-1);
  if (!final || final.t !== request.duration_s || (result.action_s !== null && !actionOnCalendar)
    || result.action_s !== expectedAction) {
    throw new Error('Le résultat de conduite est incomplet ou l’action reçue est incohérente.');
  }
  return { minimum, final, firstBelowS, marginPa: minimum.pressurePa - minimumPa, actionS: result.action_s };
}
