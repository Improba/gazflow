import type { NetworkDocument, TransientRequest } from '../services/apiV2';
import { publishedPressureMargin, type ComparisonRun } from './transientComparison';
import type { Draft } from './transientDraft';
import { emptySchedule } from './transientSchedule';

const campaigns = {
  'gazflow-active-day/v1': 'B14',
  'gazflow-active-day/v2': 'B14-BIS',
  'gazflow-active-day/v3': 'B14-SERVICE',
} as const;
type BundleVersion = keyof typeof campaigns;
export const b14V1FileDigest = 'f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512';
// Replace only with the SHA-256 of the approved raw v3 export.
const serviceFileDigest = 'ece6218a420d164acaf025060afb0b9894f64961a3cc57b76d4084f8b65a76b9';
const serviceVersion = 'gazflow-active-day/v3';
const serviceStation = 'CS02_N04_N05';
const serviceMachine = 'T_CS2_M4_2';
const refinedRelativeTolerance = 1e-10;
// Raw, review-approved bytes only. Validation of the input file does not establish hydraulic feasibility.
const verifiedFiles = new Map<string, BundleVersion>([
  [b14V1FileDigest, 'gazflow-active-day/v1'],
  ['668cdc69dd11a72942cf856fd0a5f9176594f2babbf06fc23928e15a0ff50e71', 'gazflow-active-day/v2'],
  [serviceFileDigest, serviceVersion],
]);
export const dayLabels = { nominal: 'Nominal', peak: 'Pointe', outage: 'Indisponibilité' } as const;
export type DayVariant = keyof typeof dayLabels;
type Conditions = Extract<TransientRequest['initial'], { method: 'steady' }>['conditions'];
type StudyModel = Required<Pick<TransientRequest, 'model_options' | 'closure' | 'solver_options'>>;
type BoundarySeries = NonNullable<TransientRequest['boundary_profiles']['mass_injection_kg_s']>[string];
type BoundaryProfiles = TransientRequest['boundary_profiles'] & { station_speed_per_s?: Record<string, BoundarySeries> };
type ActiveDayRequest = Omit<TransientRequest, 'delivery' | 'boundary_profiles'> & {
  initial: { method: 'steady'; conditions: Conditions };
  boundary_profiles: BoundaryProfiles;
};
type Study = {
  network_sha256: string;
  size: number;
  variant: DayVariant;
  conditions: Conditions;
  boundary_profiles: BoundaryProfiles;
};
type CalibratedStudy = Study & {
  model: StudyModel;
  candidate_id: string;
  active: string[];
  description: string;
};

type LegacyBundle = {
  schema_version: 'gazflow-active-day/v1';
  duration_s: number;
  studies: Study[];
  model: StudyModel;
};
type CalibratedBundle = {
  schema_version: 'gazflow-active-day/v2' | typeof serviceVersion;
  duration_s: number;
  studies: CalibratedStudy[];
};
export type ActiveDayBundle = (LegacyBundle | CalibratedBundle) & { fileDigest?: string };

export type ActiveDay = {
  hash: string;
  fileDigest?: string;
  campaign: typeof campaigns[BundleVersion];
  candidate?: string;
  refinedSolver?: true;
  variant: DayVariant;
  label: string;
  description: string;
  stations: string[];
  withdrawal: number[];
  pressures: { id: string; hourlyPa: number[] }[];
  stationSpeeds: { id: string; machine: string; hourlyPerS: number[] }[];
  request: ActiveDayRequest;
};
export type ActiveDayDraft = Draft & { activeDay?: ActiveDay };

export function activeDayCampaign(data: ActiveDayBundle) {
  return campaigns[data.schema_version];
}

const speedFormat = new Intl.NumberFormat('fr-FR', { minimumFractionDigits: 1, maximumFractionDigits: 1 });

export function daySpeedRpm(perSecond: number) {
  return speedFormat.format(perSecond * 60);
}

export async function readActiveDays(file: Blob): Promise<ActiveDayBundle> {
  if (file.size === 0 || file.size > 2_000_000) throw new Error('Choisir un fichier .b14 non vide de moins de 2 Mo.');
  if (!globalThis.crypto?.subtle) throw new Error('La vérification du fichier nécessite HTTPS ou localhost.');
  const bytes = await file.arrayBuffer();
  const sha = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  const fileDigest = Array.from(sha, v => v.toString(16).padStart(2, '0')).join('');
  const expectedVersion = verifiedFiles.get(fileDigest);
  if (!expectedVersion) throw new Error('Empreinte B14 différente. Utiliser un fichier de campagne reconnu par cette version de GazFlow.');
  const bundle = parseActiveDays(new TextDecoder().decode(bytes));
  if (bundle.schema_version !== expectedVersion) throw new Error('Version du fichier incompatible avec son empreinte B14.');
  return { ...bundle, fileDigest };
}

const objectValue = (value: unknown) => value != null && typeof value === 'object' && !Array.isArray(value);
const networkSizes = [11, 40, 135];

function validModel(value: StudyModel) {
  return objectValue(value) && Object.keys(value).length === 3 && objectValue(value.model_options)
    && objectValue(value.solver_options) && objectValue(value.closure);
}

function hourly(series: BoundarySeries, initial: number | undefined, goodValue: (value: number) => boolean) {
  return series?.interpolation === 'linear' && Array.isArray(series.points) && series.points.length === 25
    && series.points[0]?.value === initial
    && series.points.every((p, index) => p?.time_s === 3600 * index && Number.isFinite(p.value) && goodValue(p.value));
}

function activeStations(conditions: Conditions) {
  return Object.entries(conditions.stations ?? {})
    .filter(([, station]) => station?.command === 'in_service').map(([id]) => id);
}

function validateCalibrated(study: CalibratedStudy, name: typeof campaigns[BundleVersion]) {
  if (!validModel(study.model) || typeof study.candidate_id !== 'string' || !study.candidate_id.trim()
    || typeof study.description !== 'string' || !study.description.trim()) {
    throw new Error(`Le réglage, ses hypothèses et le modèle de chaque étude ${name} sont requis.`);
  }
  const resources = Object.keys(study);
  if (resources.some(key => ![
    'network_sha256', 'size', 'variant', 'conditions', 'boundary_profiles', 'model', 'candidate_id', 'active', 'description',
  ].includes(key))) throw new Error(`Un champ de préparation ${name} est inconnu.`);
  const stations = activeStations(study.conditions);
  if (!Array.isArray(study.active) || !stations.length || study.active.length !== stations.length
    || new Set(study.active).size !== stations.length || stations.some(id => !study.active.includes(id))) {
    throw new Error(`Les stations ${name} attendues en compression et les commandes en service diffèrent.`);
  }
  const anchors = Object.entries(study.conditions.pressure_pa_abs ?? {});
  const pressures = study.boundary_profiles.pressure_pa_abs ?? {};
  if (!anchors.length || Object.keys(pressures).length !== anchors.length || anchors.some(([id, initial]) => (
    !Object.hasOwn(pressures, id) || Object.hasOwn(study.boundary_profiles.mass_injection_kg_s ?? {}, id)
      || Object.hasOwn(study.conditions.mass_injection_kg_s ?? {}, id)
      || !hourly(pressures[id], initial, value => value > 0)
  ))) throw new Error(`Le profil de pression ${name} doit couvrir chaque référence et commencer à sa pression initiale.`);
}

function validateService(study: CalibratedStudy) {
  if (study.candidate_id !== `11-service-${study.variant}`) {
    throw new Error('La référence du réglage B14-SERVICE ne correspond pas à la variante.');
  }
  const speeds = study.boundary_profiles.station_speed_per_s;
  if (study.variant !== 'peak') {
    if (Object.hasOwn(study.boundary_profiles, 'station_speed_per_s')) {
      throw new Error('Le profil de vitesse B14-SERVICE est réservé à la pointe.');
    }
    return;
  }
  const station = study.conditions.stations?.[serviceStation];
  if (!speeds || !objectValue(speeds) || Object.keys(speeds).length !== 1
      || !Object.hasOwn(speeds, serviceStation) || station?.command !== 'in_service'
      || station.setpoint?.quantity !== 'speed_per_s' || station.setpoint.machine_id !== serviceMachine
      || Object.hasOwn(station.fixed_machine_speed_per_s ?? {}, serviceMachine)
      || !hourly(speeds[serviceStation], station.setpoint.value, value => value > 0)) {
    throw new Error('Le profil de vitesse de pointe B14-SERVICE doit suivre la machine de CS02 et partir de sa consigne initiale.');
  }
}

/** Structural validation follows the digest check performed by readActiveDays. */
export function parseActiveDays(text: string): ActiveDayBundle {
  const bundle: LegacyBundle | CalibratedBundle = JSON.parse(text);
  const service = bundle?.schema_version === serviceVersion;
  const sizes = service ? [11] : networkSizes;
  if (!bundle || !Object.hasOwn(campaigns, bundle.schema_version)
    || bundle.duration_s !== 86400 || !Array.isArray(bundle.studies) || bundle.studies.length !== sizes.length * 3
    || bundle.studies.some(item => !item || !sizes.includes(item.size))) {
    throw new Error('Version ou journées B14 non reconnues.');
  }
  if (bundle.schema_version === 'gazflow-active-day/v1' && !validModel(bundle.model)) {
    throw new Error('Le modèle B14 d’origine est requis.');
  }
  const hashes = new Set<string>();
  const allowedProfiles = ['mass_injection_kg_s', 'pressure_pa_abs', ...(service ? ['station_speed_per_s'] : [])];
  for (const size of sizes) {
    const studies = bundle.studies.filter(item => item.size === size);
    const hash = studies[0]?.network_sha256;
    if (studies.length !== 3 || !/^[0-9a-f]{64}$/.test(hash) || hashes.has(hash)
        || studies.some(item => item.network_sha256 !== hash)
        || Object.keys(dayLabels).some(v => !studies.some(item => item.variant === v))) {
      throw new Error(`Trois variantes distinctes de la même révision sont requises pour GasLib-${size}.`);
    }
    hashes.add(hash);
    for (const study of studies) {
      if (!objectValue(study.conditions) || !objectValue(study.boundary_profiles)
        || Object.keys(study.boundary_profiles).some(field => !allowedProfiles.includes(field))) {
        throw new Error('Conditions ou profils B14 non reconnus.');
      }
      const profiles = Object.entries(study.boundary_profiles.mass_injection_kg_s ?? {});
      if (!profiles.length || profiles.some(([id, profile]) => !hourly(profile, study.conditions.mass_injection_kg_s?.[id], value => value < 0))) {
        throw new Error('Profil de soutirage horaire incomplet ou incompatible avec les conditions initiales.');
      }
    }
  }
  if (bundle.schema_version !== 'gazflow-active-day/v1') {
    const name = activeDayCampaign(bundle);
    if (Object.keys(bundle).some(key => !['schema_version', 'duration_s', 'studies'].includes(key))) {
      throw new Error(`Chaque étude ${name} déclare son propre modèle et ses commandes.`);
    }
    for (const study of bundle.studies) {
      validateCalibrated(study, name);
      if (service) validateService(study);
    }
  }
  return bundle;
}

function legacyDescription(size: number, variant: DayVariant) {
  const effect = variant === 'outage'
    ? size === 11 ? 'CS01 en dérivation pendant toute la journée.' : 'Injection de source_2 nulle pendant toute la journée.'
    : variant === 'peak' ? 'Pointe de 3 % à 6 h.' : 'Modulation journalière de ±1 %.';
  const base = size === 11 ? 'Débits de l’étude de service.' : 'Débits de base à 40 % de la nomination.';
  return `${base} ${effect}`;
}

function selectedStudy(data: ActiveDayBundle, doc: NetworkDocument, variant: DayVariant) {
  const match = (item: Study) => item.network_sha256 === doc.network_sha256
    && item.size === doc.network.nodes.length && item.variant === variant;
  if (data.schema_version !== 'gazflow-active-day/v1') return data.studies.find(match);
  const study = data.studies.find(match);
  return study && {
    ...study, model: data.model, candidate_id: undefined, active: activeStations(study.conditions),
    description: legacyDescription(study.size, variant),
  };
}

export function supportsActiveDayPrecision(data: ActiveDayBundle, doc: NetworkDocument): boolean {
  return data.schema_version === 'gazflow-active-day/v1' && data.fileDigest === b14V1FileDigest
    && doc.network.nodes.length === 11 && data.model.solver_options.relative_tolerance === 1e-8
    && data.studies.some(study => study.size === 11 && study.network_sha256 === doc.network_sha256);
}

export function activeDayDraft(
  data: ActiveDayBundle, doc: NetworkDocument, variant: DayVariant, refinedSolver = false,
): ActiveDayDraft & { activeDay: ActiveDay } {
  const entry = selectedStudy(data, doc, variant);
  if (!entry) throw new Error('Cette révision du réseau ne correspond pas au fichier B14.');
  if (refinedSolver && !supportsActiveDayPrecision(data, doc)) {
    throw new Error('La précision renforcée requiert le fichier B14 v1 vérifié et sa révision GasLib-11.');
  }
  const { pressure_pa_abs, ...initial } = entry.conditions;
  const [anchor] = Object.keys(pressure_pa_abs);
  const bar = pressure_pa_abs[anchor] / 1e5;
  const stations = entry.active;
  if (!Number.isFinite(bar) || bar <= 0 || !stations.length
    || (data.schema_version === 'gazflow-active-day/v1' && Object.keys(pressure_pa_abs).length !== 1)) {
    throw new Error('Une pression de référence valide et au moins une station en service sont requises.');
  }
  const profiles = Object.values(entry.boundary_profiles.mass_injection_kg_s ?? {});
  const fixedWithdrawal = Object.entries(initial.mass_injection_kg_s ?? {})
    .filter(([id, rate]) => rate < 0 && !Object.hasOwn(entry.boundary_profiles.mass_injection_kg_s ?? {}, id))
    .reduce((total, [, rate]) => total - rate, 0);
  const withdrawal = Array.from({ length: 25 }, (_, h) =>
    profiles.reduce((total, p) => total - p.points[h].value, fixedWithdrawal));
  const pressures = Object.entries(pressure_pa_abs).map(([id, initialPa]) => ({
    id, hourlyPa: entry.boundary_profiles.pressure_pa_abs?.[id]?.points.map(point => point.value) ?? Array<number>(25).fill(initialPa),
  }));
  const stationSpeeds = Object.entries(entry.boundary_profiles.station_speed_per_s ?? {}).flatMap(([id, profile]) => {
    const station = entry.conditions.stations?.[id];
    return station?.command === 'in_service' && station.setpoint.quantity === 'speed_per_s'
      ? [{ id, machine: station.setpoint.machine_id, hourlyPerS: profile.points.map(point => point.value) }]
      : [];
  });
  const model = refinedSolver ? {
    ...entry.model, solver_options: { ...entry.model.solver_options, relative_tolerance: refinedRelativeTolerance },
  } : entry.model;
  const request: ActiveDayRequest = {
    ...model, network_id: doc.network_id, duration_s: data.duration_s,
    initial: { method: 'steady', conditions: entry.conditions }, boundary_profiles: entry.boundary_profiles,
  };
  return {
    activeDay: { hash: doc.network_sha256, fileDigest: data.fileDigest,
      campaign: activeDayCampaign(data),
      ...(refinedSolver ? { refinedSolver: true as const } : {}),
      candidate: entry.candidate_id, variant, label: dayLabels[variant],
      description: entry.description, stations, withdrawal, pressures, stationSpeeds, request },
    networkId: doc.network_id, pressureNode: anchor, pressureBar: bar, duration: data.duration_s,
    outputCount: null, mode: 'linear', points: [], schedule: emptySchedule(),
    initialJson: JSON.stringify(initial), profilesJson: JSON.stringify(entry.boundary_profiles),
    modelJson: JSON.stringify(model),
  };
}

export function requireActiveRevision(input: ActiveDayDraft, network: NetworkDocument) {
  if (input.activeDay && (input.activeDay.hash !== network.network_sha256 || input.networkId !== network.network_id)) {
    throw new Error('La révision du réseau a changé. Recharger le réseau avant de choisir une journée.');
  }
}

/** Only evidence actually published by the server can be checked here. */
export function activeDayIssues(day: ActiveDay, run: ComparisonRun): string[] {
  const issues: string[] = [];
  if (run.networkHash !== day.hash) issues.push('La révision calculée diffère de la révision attendue.');
  if (!run.steps.length && run.acceptedCount === 0 && ['not_converged', 'ill_posed'].includes(run.status)) {
    issues.push(`Aucun pas accepté sur 24 h. Échec à l’initialisation ou au premier pas. ${run.reason || run.status}`);
    return issues;
  }
  if (!run.equilibrium) issues.push('Équilibre initial indisponible. Consulter le rapport du banc.');
  else if (!run.equilibrium.is_equilibrium) issues.push('Départ hors équilibre selon le moteur. Vérifier les consignes et les profils initiaux.');
  const summary = run.summary;
  if (run.status !== 'converged' || summary?.last_accepted_time_s !== 86400 || run.steps.at(-1)?.time_s !== 86400
      || run.steps.length !== summary?.accepted_steps || run.steps.length < 288) {
    issues.push('Les 24 h ne sont pas couvertes par des résultats complets.');
  }
  const residual = summary?.residual.signed_kg;
  if (residual == null || !Number.isFinite(residual) || Math.abs(residual) > 1e-7
      || summary?.residual.coverage.complete !== run.steps.length) {
    issues.push('Bilan massique absent ou au-delà de 10⁻⁷ kg.');
  }
  const pressure = publishedPressureMargin(run);
  if (!pressure || pressure.value < -1) issues.push('Pression nodale hors tolérance ou non vérifiable.');
  for (const id of day.stations) {
    const report = summary?.stations?.[id];
    if (!report || report.modes.compression !== run.steps.length || !report.margins.length
        || report.margins.some(m => m.violated_steps || m.observed_steps !== run.steps.length)) {
      issues.push(`${id} · compression ou limites de machine non confirmées.`);
    }
  }
  for (const { id, machine } of day.stationSpeeds) {
    const steps = summary?.accepted_steps;
    if (!steps || !summary?.stations?.[id]?.margins.some(margin =>
      margin.equation === 'setpoint' && margin.subject === machine
      && margin.observed_steps === steps && margin.active_steps === steps && margin.violated_steps === 0)) {
      issues.push(`${id} · suivi de la consigne de vitesse de ${machine} non confirmé sur tous les pas acceptés.`);
    }
  }
  return issues;
}
