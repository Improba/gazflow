const schema = 'gazflow-hydrates-profile/v1';
const model = 'gazflow-e08-srd156-v1';
const maxSegments = 1000;

export const hydrateReasonLabels = {
  missing_state: 'Pression et température locales indisponibles.',
  model_unavailable: 'Référence du modèle indisponible.',
  missing_humidity: 'Point de rosée sur eau liquide manquant.',
  missing_or_unexpected_field: 'Donnée d’entrée manquante ou inattendue.',
  unsupported_composition: 'Composition du gaz ou de la phase aqueuse hors du domaine du modèle.',
  missing_humidity_source: 'Source de la mesure d’humidité manquante.',
  invalid_measurement: 'Mesure invalide.',
  invalid_uncertainty_or_dew_pressure: 'Incertitude invalide ou pression de rosée incompatible avec la pression locale.',
  outside_temperature_range: 'Température ou point de rosée hors du domaine de référence.',
  outside_pressure_range: 'Pression hors du domaine de référence.',
  conflicting_reference: 'Mesures de référence en désaccord à cette pression.',
  liquid_dew_point_not_separated_from_hydrate: 'Rosée liquide préalable à l’équilibre des hydrates non établie.',
  dew_point_overlap: 'Les plages de température et de rosée se recouvrent.',
  hydrate_boundary_overlap: 'La plage de température recouvre la frontière des hydrates.',
} as const;

type Reason = keyof typeof hydrateReasonLabels;
type Water = 'condensation_possible' | 'above_dew_point' | 'indeterminate';
type Hydrate = 'possible' | 'above_boundary' | 'indeterminate';

type Segment = {
  from_m: number;
  to_m: number;
  pressure_pa_abs: number | null;
  temperature_k: number | null;
  free_water: Water;
  hydrate: Hydrate;
  reason: Reason | null;
};

type Pipe = { id: string; length_m: number; segments: Segment[] };

export type HydratesProfile = {
  study: string;
  time_utc: string;
  input_sha256: string;
  model: typeof model;
  pipes: Pipe[];
};

function require(condition: unknown, detail: string): asserts condition {
  if (!condition) throw new Error(`Profil R23 incohérent. ${detail}`);
}

function isObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function record(value: unknown, fields: string[], detail: string): Record<string, unknown> {
  require(isObject(value) && Object.keys(value).length === fields.length &&
    fields.every(field => Object.hasOwn(value, field)), detail);
  return value;
}

function text(value: unknown, maxLength: number): value is string {
  return typeof value === 'string' && value.length <= maxLength && value === value.trim() &&
    /^[\p{L}\p{M}\p{N}\p{P}\p{S} ]+$/u.test(value);
}

function positive(value: unknown): value is number {
  return typeof value === 'number' && value > 0 && value <= 2 ** 53;
}

function utc(value: unknown): value is string {
  if (typeof value !== 'string' || value.length !== 20 || value.startsWith('0000') ||
      !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/.test(value)) return false;
  const date = new Date(value);
  return Number.isFinite(date.getTime()) && date.toISOString() === value.replace('Z', '.000Z');
}

function isReason(value: unknown): value is Reason {
  return typeof value === 'string' && Object.hasOwn(hydrateReasonLabels, value);
}

function readSegment(value: unknown, from: number, length: number, location: string): Segment {
  const data = record(value, ['from_m', 'to_m', 'pressure_pa_abs', 'temperature_k', 'free_water', 'hydrate', 'reason'],
    `${location} Champs manquants ou inattendus.`);
  const { from_m, to_m, pressure_pa_abs, temperature_k, free_water, hydrate, reason } = data;
  require(from_m === from && positive(to_m) && to_m > from && to_m <= length,
    `${location} Bornes invalides, discontinues ou hors de la conduite.`);
  require(reason === null || isReason(reason), `${location} Motif inconnu.`);
  require((reason === 'missing_state' && pressure_pa_abs === null && temperature_k === null) ||
    (reason !== 'missing_state' && positive(pressure_pa_abs) && positive(temperature_k)),
  `${location} Pression ou température invalide.`);
  require(free_water === 'condensation_possible' || free_water === 'above_dew_point' || free_water === 'indeterminate',
    `${location} État de l’eau libre inconnu.`);
  require(hydrate === 'possible' || hydrate === 'above_boundary' || hydrate === 'indeterminate',
    `${location} État des hydrates inconnu.`);
  if (reason === null) {
    require((free_water === 'condensation_possible' && hydrate === 'possible') ||
      (free_water !== 'indeterminate' && hydrate === 'above_boundary'), `${location} États ou motif incompatibles.`);
  } else if (reason === 'hydrate_boundary_overlap') {
    require(free_water === 'condensation_possible' && hydrate === 'indeterminate', `${location} États ou motif incompatibles.`);
  } else {
    require(free_water === 'indeterminate' && hydrate === 'indeterminate', `${location} États ou motif incompatibles.`);
  }
  return { from_m, to_m, pressure_pa_abs, temperature_k, free_water, hydrate, reason };
}

/** Recognises the offline R23 reader's report before the server archive upload. */
export function readHydratesProfile(content: string): HydratesProfile | undefined {
  let value: unknown;
  try { value = JSON.parse(content); } catch { throw new Error('Le fichier sélectionné contient un JSON invalide.'); }
  if (!isObject(value)) return undefined;
  const version = value.schema_version;
  if (!(typeof version === 'string' && version.startsWith('gazflow-hydrates-profile/')) && value.model !== model) {
    return undefined;
  }
  require(version === schema, 'Version du profil inconnue.');
  const data = record(value, ['schema_version', 'study', 'time_utc', 'input_sha256', 'model', 'pipes'],
    'Champs du profil manquants ou inattendus.');
  const { study, time_utc, input_sha256 } = data;
  require(data.model === model, 'Référence du modèle inconnue.');
  require(text(study, 120), 'Nom d’étude absent ou trop long.');
  require(utc(time_utc), 'Instant UTC invalide.');
  require(typeof input_sha256 === 'string' && input_sha256.length === 64 && /^[0-9a-f]{64}$/.test(input_sha256),
    'Empreinte SHA-256 invalide.');
  require(Array.isArray(data.pipes) && data.pipes.length > 0, 'Liste des conduites vide ou invalide.');
  require(data.pipes.length <= maxSegments, 'Le profil dépasse la limite de 1 000 tronçons.');
  const ids = new Set<string>();
  let count = 0;
  const pipes = data.pipes.map((value: unknown, index: number): Pipe => {
    const location = `Conduite ${index + 1}.`;
    const { id, length_m, segments } = record(value, ['id', 'length_m', 'segments'],
      `${location} Champs manquants ou inattendus.`);
    require(text(id, 80) && !ids.has(id), `${location} Identifiant absent, trop long ou en double.`);
    ids.add(id);
    require(positive(length_m), `${location} Longueur invalide.`);
    require(Array.isArray(segments) && segments.length > 0, `${location} Liste des tronçons vide ou invalide.`);
    count += segments.length;
    require(count <= maxSegments, 'Le profil dépasse la limite de 1 000 tronçons.');
    let from = 0;
    const validated = segments.map((segment: unknown, position: number) => {
      const read = readSegment(segment, from, length_m, `${location} Tronçon ${position + 1}.`);
      from = read.to_m;
      return read;
    });
    require(from === length_m, `${location} Les tronçons ne couvrent pas toute la conduite.`);
    return { id, length_m, segments: validated };
  });
  return { study, time_utc, input_sha256, model, pipes };
}
