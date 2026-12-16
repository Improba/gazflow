import type { TransientRequest } from '../services/apiV2';
import { elapsed, number } from './transientComparison';
import { demandModes, demandSeries, type DemandMode, type DemandPoint } from './transientDemand';
import { transientOutputs } from './transientOutputs';

type InitialConditions = Extract<TransientRequest['initial'], { method: 'steady' }>['conditions'];
type ModelOptions = Pick<TransientRequest, 'model_options' | 'solver_options' | 'closure'
  | 'injection_composition_knots' | 'injection_temperature_knots'>;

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
};

export function copyDraft(input: Draft): Draft {
  return { ...input, points: input.points.map(point => ({ ...point })) };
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
  if (original.duration !== next.duration) differences.push(`Durée : ${elapsed(original.duration)} → ${elapsed(next.duration)}`);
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

export function buildTransientRequest(input: Draft): Omit<TransientRequest, 'delivery'> {
  if (!input.networkId || !input.pressureNode) throw new Error('Choisir le réseau et le nœud à pression imposée.');
  const conditions = parseObject<Partial<InitialConditions>>(input.initialJson, 'Les conditions initiales');
  const boundary_profiles = parseObject<TransientRequest['boundary_profiles']>(input.profilesJson, 'Le profil');
  const model = input.modelJson.trim()
    ? parseObject<ModelOptions>(input.modelJson, 'Les options') : { preset: 'gaz_h' };
  if (input.demandNode) {
    if (input.demandNode === input.pressureNode) throw new Error('Choisir un autre nœud pour le soutirage.');
    const profile = demandSeries(input.points, input.mode, input.duration);
    conditions.mass_injection_kg_s = {
      ...conditions.mass_injection_kg_s, [input.demandNode]: profile.points[0].value,
    };
    boundary_profiles.mass_injection_kg_s = {
      ...boundary_profiles.mass_injection_kg_s, [input.demandNode]: profile,
    };
  }
  return {
    ...model,
    ...transientOutputs(input.duration, input.outputCount),
    network_id: input.networkId,
    duration_s: input.duration,
    initial: {
      method: 'steady',
      conditions: {
        ...conditions,
        pressure_pa_abs: { ...conditions.pressure_pa_abs, [input.pressureNode]: input.pressureBar * 1e5 },
      },
    },
    boundary_profiles,
  };
}
