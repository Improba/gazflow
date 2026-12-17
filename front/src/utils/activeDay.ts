import type { NetworkDocument, TransientRequest } from '../services/apiV2';
import { publishedPressureMargin, type ComparisonRun } from './transientComparison';
import type { Draft } from './transientDraft';
import { emptySchedule } from './transientSchedule';

// Exactly the file produced by the Rust B14 input check. Never include the local corpus.
const expectedDigest = 'f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512';
export const dayLabels = { nominal: 'Nominal', peak: 'Pointe', outage: 'Indisponibilité' } as const;
export type DayVariant = keyof typeof dayLabels;
type Conditions = Extract<TransientRequest['initial'], { method: 'steady' }>['conditions'];
type Study = {
  network_sha256: string;
  size: number;
  variant: DayVariant;
  conditions: Conditions;
  boundary_profiles: TransientRequest['boundary_profiles'];
};

export type ActiveDayBundle = {
  schema_version: 'gazflow-active-day/v1';
  duration_s: number;
  studies: Study[];
  model: Required<Pick<TransientRequest, 'model_options' | 'closure' | 'solver_options'>>;
};

type ActiveDay = {
  hash: string;
  variant: DayVariant;
  label: string;
  anchor: string;
  bar: number;
  description: string;
  stations: string[];
  withdrawal: number[];
};
export type ActiveDayDraft = Draft & { activeDay?: ActiveDay };

export async function readActiveDays(file: Blob): Promise<ActiveDayBundle> {
  if (file.size === 0 || file.size > 2_000_000) throw new Error('Choisir un fichier .b14 non vide de moins de 2 Mo.');
  if (!globalThis.crypto?.subtle) throw new Error('La vérification du fichier nécessite HTTPS ou localhost.');
  const bytes = await file.arrayBuffer();
  const sha = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  if (Array.from(sha, v => v.toString(16).padStart(2, '0')).join('') !== expectedDigest) {
    throw new Error('Empreinte B14 différente. Utiliser le fichier original de cette version du banc.');
  }
  return parseActiveDays(new TextDecoder().decode(bytes));
}

/** The file digest authenticates the exact model and all controls before parsing. */
export function parseActiveDays(text: string): ActiveDayBundle {
  const bundle: ActiveDayBundle = JSON.parse(text);
  if (bundle.schema_version !== 'gazflow-active-day/v1' || bundle.duration_s !== 86400
      || bundle.studies.length !== 9) throw new Error('Les neuf journées de 24 h sont requises.');
  const hashes = new Set<string>();
  for (const size of [11, 40, 135]) {
    const studies = bundle.studies.filter(item => item.size === size);
    const hash = studies[0]?.network_sha256;
    if (studies.length !== 3 || !/^[0-9a-f]{64}$/.test(hash) || hashes.has(hash)
        || studies.some(item => item.network_sha256 !== hash)
        || Object.keys(dayLabels).some(v => !studies.some(item => item.variant === v))) {
      throw new Error(`Trois variantes distinctes de la même révision sont requises pour GasLib-${size}.`);
    }
    hashes.add(hash);
    for (const study of studies) {
      const profiles = Object.entries(study.boundary_profiles.mass_injection_kg_s ?? {});
      if (!profiles.length || profiles.some(([id, profile]) => profile.interpolation !== 'linear'
          || profile.points.length !== 25 || profile.points[0]?.value !== study.conditions.mass_injection_kg_s?.[id]
          || profile.points.some((p, index) => p.time_s !== 3600 * index || !Number.isFinite(p.value) || p.value >= 0))) {
        throw new Error('Profil de soutirage horaire incomplet ou incompatible avec les conditions initiales.');
      }
    }
  }
  return bundle;
}

export function activeDayDraft(
  data: ActiveDayBundle, doc: NetworkDocument, variant: DayVariant,
): ActiveDayDraft & { activeDay: ActiveDay } {
  const entry = data.studies.find(item => item.network_sha256 === doc.network_sha256
    && item.size === doc.network.nodes.length && item.variant === variant);
  if (!entry) throw new Error('Cette révision du réseau ne correspond pas au fichier B14.');
  const { pressure_pa_abs, ...initial } = entry.conditions;
  const [anchor] = Object.keys(pressure_pa_abs);
  const bar = pressure_pa_abs[anchor] / 1e5;
  const stations = Object.entries(initial.stations ?? {})
    .filter(([, station]) => station.command === 'in_service').map(([id]) => id);
  if (Object.keys(pressure_pa_abs).length !== 1 || !Number.isFinite(bar) || bar <= 0 || !stations.length) {
    throw new Error('Il faut une seule pression de référence et au moins une station en service.');
  }
  const profiles = Object.values(entry.boundary_profiles.mass_injection_kg_s ?? {});
  const withdrawal = Array.from({ length: 25 }, (_, h) =>
    profiles.reduce((total, p) => total - p.points[h].value, 0));
  const effect = variant === 'outage'
    ? entry.size === 11 ? 'CS01 en dérivation pendant toute la journée.' : 'Injection de source_2 nulle pendant toute la journée.'
    : variant === 'peak' ? 'Pointe de 3 % à 6 h.' : 'Modulation journalière de ±1 %.';
  const base = entry.size === 11 ? 'Débits de l’étude de service.' : 'Débits de base à 40 % de la nomination.';
  return {
    activeDay: { hash: doc.network_sha256, variant, label: dayLabels[variant], description: `${base} ${effect}`,
      stations, withdrawal, anchor, bar },
    networkId: doc.network_id, pressureNode: anchor, pressureBar: bar, duration: data.duration_s,
    outputCount: null, mode: 'linear', points: [], schedule: emptySchedule(),
    initialJson: JSON.stringify(initial), profilesJson: JSON.stringify(entry.boundary_profiles),
    modelJson: JSON.stringify(data.model),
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
  return issues;
}
