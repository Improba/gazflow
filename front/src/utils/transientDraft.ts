import type { NetworkDocument, TransientRequest } from '../services/apiV2';
import { elapsed, number } from './transientComparison';
import { demandModes, demandSeries, type DemandMode, type DemandPoint } from './transientDemand';
import { checkRefinement } from './transientRefinement';
import { transientOutputs } from './transientOutputs';
import { gasDayPeriod, type GasDay, type TimelineTime } from './gasDay';
import { compileSchedule, type ScheduleDraft } from './transientSchedule';

type InitialConditions = Extract<TransientRequest['initial'], { method: 'steady' }>['conditions'];
type ModelOptions = Pick<TransientRequest, 'model_options' | 'solver_options' | 'closure'
  | 'post_jump' | 'step_windows' | 'parcel_refinement' | 'parcel_reduction'
  | 'gerg_isothermal_table' | 'injection_composition_knots' | 'injection_temperature_knots'>;

export type Draft = {
  networkId?: string;
  pressureNode?: string;
  pressureBar: number;
  duration: number;
  outputCount: number | '' | null;
  demandNode?: string | null;
  mode: DemandMode;
  points: DemandPoint[];
  initialJson: string;
  profilesJson: string;
  modelJson: string;
  day?: GasDay;
  schedule?: ScheduleDraft;
};

export function copyDraft(input: Draft): Draft {
  const time = (t: TimelineTime) => typeof t === 'number' ? t : { ...t };
  const schedule = input.schedule;
  return {
    ...input, points: input.points.map(point => ({ ...point })),
    day: input.day && { ...input.day },
    schedule: schedule && {
      scheduled: schedule.scheduled.map(row => ({ ...row, time: time(row.time), command: { ...row.command } })),
      conditional: schedule.conditional.map(row => ({ ...row, command: { ...row.command } })),
      profiles: schedule.profiles.map(row => ({
        ...row, points: row.points.map(point => ({ ...point, time: time(point.time) })),
      })),
      compositions: schedule.compositions.map(row => ({
        ...row, time: time(row.time), fractions: row.fractions.map(fraction => ({ ...fraction })),
      })),
    },
  };
}

export function plannedDuration(input: Draft): number {
  if (!input.day) return input.duration;
  try { return gasDayPeriod(input.day).duration; } catch { return 0; }
}

export function inputDifferences(
  original: Draft, next: Draft,
  revisions?: { original: string; next?: string },
): string[] {
  const differences: string[] = [];
  if (original.networkId !== next.networkId) differences.push(`Réseau : ${original.networkId} → ${next.networkId || 'non choisi'}`);
  else if (revisions?.next && revisions.original !== revisions.next) {
    differences.push('La révision du réseau a changé.');
  }
  if (original.pressureNode !== next.pressureNode || original.pressureBar !== next.pressureBar) {
    differences.push(`Pression initiale : ${original.pressureNode}, ${original.pressureBar} bar abs → ${next.pressureNode || 'nœud non choisi'}, ${next.pressureBar} bar abs`);
  }
  const originalDuration = plannedDuration(original);
  const nextDuration = plannedDuration(next);
  if (originalDuration !== nextDuration) differences.push(`Durée : ${elapsed(originalDuration)} → ${elapsed(nextDuration)}`);
  if (original.outputCount !== next.outputCount) {
    differences.push(`Nombre de sorties : ${original.outputCount || 'tous les pas'} → ${next.outputCount || 'tous les pas'}. Les instants imposés peuvent modifier les pas de calcul.`);
  }
  if (original.demandNode !== next.demandNode) {
    differences.push(`Nœud de soutirage : ${original.demandNode || 'aucun'} → ${next.demandNode || 'aucun'}`);
  }
  if (original.mode !== next.mode && (original.demandNode || next.demandNode)) {
    const label = (mode: DemandMode) => demandModes.find(option => option.value === mode)?.label;
    differences.push(`Transitions : ${label(original.mode)} → ${label(next.mode)}`);
  }
  if (JSON.stringify(original.points) !== JSON.stringify(next.points) && (original.demandNode || next.demandNode)) {
    const before = new Map(original.points.map(point => [point.time, point.flow]));
    const after = new Map(next.points.map(point => [point.time, point.flow]));
    for (const time of new Set([...before.keys(), ...after.keys()])) {
      const first = before.get(time);
      const last = after.get(time);
      if (first === last) continue;
      const label = (value: DemandPoint['flow'] | undefined) => typeof value === 'number' ? `${number(value)} kg/s` : 'non renseignée';
      differences.push(`Demande à ${typeof time === 'number' ? elapsed(time) : 'un instant non renseigné'} : ${label(first)} → ${label(last)}`);
    }
  }
  if (JSON.stringify(original.day) !== JSON.stringify(next.day)) differences.push('Calendrier de la journée gazière modifié.');
  for (const [field, label] of [
    ['scheduled', 'Manœuvres programmées'], ['conditional', 'Déclenchements conditionnels'],
    ['profiles', 'Profils aux frontières'], ['compositions', 'Recettes d’injection'],
  ] as const) {
    const compare = (draft: Draft) => JSON.stringify(draft.schedule?.[field] ?? [], (key, value: unknown) =>
      key === 'key' ? undefined : value);
    if (compare(original) !== compare(next)) differences.push(`${label} modifiés.`);
  }
  if (original.initialJson !== next.initialJson || original.profilesJson !== next.profilesJson
      || original.modelJson !== next.modelJson) differences.push('Options avancées modifiées.');
  return differences;
}

function parseObject<T extends object>(text: string, label: string): T {
  try {
    const value = JSON.parse(text);
    if (!value || Array.isArray(value) || typeof value !== 'object') throw new Error();
    return value as T;
  } catch {
    throw new Error(`${label} doit contenir un objet JSON.`);
  }
}

const qualityDefaults: ModelOptions = {
  model_options: {
    eos: 'gerg2008', friction: 'colebrook_white', convective_term: false, thermal: false, quality: true,
    reference_conditions: { temperature_k: 273.15, pressure_pa: 101_325 },
  },
  solver_options: {
    relative_tolerance: 1e-8, continuity_tolerance: 1e-12, ncp_switch_residual: 1e-4,
    max_iterations: 80, integrator: 'implicit_euler', step_control: {
      adaptive: true, min_seconds: 0.1, max_seconds: 300, max_step_ratio: 2, relative_tolerance: 1e-4,
      absolute_density_kg_m3: 1e-6, absolute_flow_kg_s: 1e-6, absolute_temperature_k: 1e-3,
      error_estimator: 'step_doubling',
    },
  },
  closure: {
    temperature_k: 288.15, mole_fractions: { CH4: 1 }, eos: { model: 'gerg2008' },
    quality: {
      combustion_temperature: 'c15', metering_temperature: 'c15', max_iterations: 80,
      damping: 0.85, mole_fraction_tolerance: 1e-10,
    },
  },
};

export function defaultTransientModel(hasComposition: boolean) {
  return hasComposition ? qualityDefaults : { preset: 'gaz_h' };
}

export function buildTransientRequest(
  input: Draft, network?: NetworkDocument['network'],
): Omit<TransientRequest, 'delivery'> {
  if (!input.networkId || !input.pressureNode) throw new Error('Choisir le réseau et le nœud à pression imposée.');
  const initial = parseObject<Partial<InitialConditions>>(input.initialJson, 'Les conditions initiales');
  const conditions: InitialConditions = {
    ...initial,
    pressure_pa_abs: { ...initial.pressure_pa_abs, [input.pressureNode]: input.pressureBar * 1e5 },
  };
  const boundary_profiles = parseObject<TransientRequest['boundary_profiles']>(input.profilesJson, 'Le profil');
  const day = input.day && gasDayPeriod(input.day);
  const duration = day?.duration ?? input.duration;
  const hasTimeline = input.schedule && Object.values(input.schedule).some(rows => rows.length > 0);
  if (hasTimeline && !network) throw new Error('Choisir un réseau avant de valider la chronologie.');
  const timeline = input.schedule && network && compileSchedule(input.schedule, network, duration, input.day);
  const hasComposition = !!timeline && timeline.injection_composition_knots.length > 0;
  const explicitModel = input.modelJson.trim() ? parseObject<ModelOptions>(input.modelJson, 'Les options') : undefined;
  if (explicitModel) {
    checkRefinement(explicitModel, duration);
    for (const field of ['events', 'conditional_events'] as const) {
      if (timeline?.[field].length && Object.hasOwn(explicitModel, field)) {
        throw new Error(`La chronologie et les options avancées définissent toutes deux le champ ${field}.`);
      }
    }
    if (day && Object.hasOwn(explicitModel, 'calendar_origin')) {
      throw new Error('Choisir une seule origine pour la journée gazière.');
    }
  }
  if (hasComposition && explicitModel && (!explicitModel.model_options?.quality || !explicitModel.closure?.quality)) {
    throw new Error('Activer le suivi de composition dans le modèle choisi ou utiliser les réglages de la chronologie.');
  }
  if (hasComposition && explicitModel?.injection_composition_knots?.length) {
    throw new Error('Saisir les recettes d’injection dans la chronologie ou dans les options avancées.');
  }
  const model = explicitModel ?? defaultTransientModel(hasComposition);
  if (input.demandNode) {
    if (input.demandNode === input.pressureNode) throw new Error('Choisir un autre nœud pour le soutirage.');
    if (Object.hasOwn(boundary_profiles.mass_injection_kg_s ?? {}, input.demandNode)) {
      throw new Error(`Le profil de soutirage de ${input.demandNode} existe déjà dans les autres profils.`);
    }
    const profile = demandSeries(input.points, input.mode, duration);
    conditions.mass_injection_kg_s = {
      ...conditions.mass_injection_kg_s, [input.demandNode]: profile.points[0].value,
    };
    boundary_profiles.mass_injection_kg_s = {
      ...boundary_profiles.mass_injection_kg_s, [input.demandNode]: profile,
    };
  }
  if (timeline) {
    for (const field of ['pressure_pa_abs', 'mass_injection_kg_s'] as const) {
      for (const [node, series] of Object.entries(timeline.profile_maps[field] ?? {})) {
        const other = field === 'pressure_pa_abs' ? 'mass_injection_kg_s' : 'pressure_pa_abs';
        if (Object.hasOwn(conditions[other] ?? {}, node) || Object.hasOwn(boundary_profiles[other] ?? {}, node)) {
          throw new Error(`Pression et débit sont imposés ensemble sur ${node}.`);
        }
        if (Object.hasOwn(boundary_profiles[field] ?? {}, node)) {
          throw new Error(`Le profil de ${node} existe déjà dans le formulaire ou les options avancées.`);
        }
        conditions[field] = { ...conditions[field], [node]: series.points[0].value };
        boundary_profiles[field] = { ...boundary_profiles[field], [node]: series };
      }
    }
  }
  return {
    ...model,
    ...transientOutputs(duration, input.outputCount),
    ...(day ? { calendar_origin: day.origin } : {}),
    ...(timeline?.events.length ? { events: timeline.events } : {}),
    ...(timeline?.conditional_events.length ? { conditional_events: timeline.conditional_events } : {}),
    ...(hasComposition ? { injection_composition_knots: timeline.injection_composition_knots } : {}),
    network_id: input.networkId,
    duration_s: duration,
    initial: {
      method: 'steady',
      conditions,
    },
    boundary_profiles,
  };
}
