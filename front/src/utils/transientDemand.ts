import type { TransientRequest } from '../services/apiV2';

type BoundarySeries = NonNullable<TransientRequest['boundary_profiles']['mass_injection_kg_s']>[string];

export type DemandPoint = { time: number | ''; flow: number | '' };
export type DemandMode = 'step' | 'linear' | 'centered';

export const demandModes = [
  { label: 'Paliers', value: 'step' },
  { label: 'Linéaire entre les points', value: 'linear' },
  { label: 'Paliers lissés sur 10 min', value: 'centered' },
] as const;

export function demandSeries(
  points: readonly DemandPoint[],
  mode: DemandMode,
  duration: number,
): BoundarySeries {
  if (!points.length || points[0].time !== 0) throw new Error('Le profil de demande doit commencer à 0 s.');
  const input = points.map(({ time, flow }, i) => {
    if (typeof time !== 'number' || !Number.isFinite(time) || time > duration
        || (i > 0 && time <= Number(points[i - 1].time))) {
      throw new Error('Les instants de demande doivent être croissants et compris dans la journée.');
    }
    if (typeof flow !== 'number' || !Number.isFinite(flow) || flow < 0) {
      throw new Error('Saisir chaque demande en kg/s avec une valeur positive ou nulle.');
    }
    return { time_s: time, value: flow === 0 ? 0 : -flow };
  });
  if (mode !== 'centered') return { interpolation: mode, points: input };

  const profile = [input[0]];
  for (let i = 1; i < input.length; i++) {
    const before = input[i - 1];
    const current = input[i];
    const start = current.time_s - 300;
    const end = current.time_s + 300;
    if (start <= profile[profile.length - 1].time_s || end >= duration) {
      throw new Error('Pour le lissage, réserver 5 min de part et d’autre de chaque changement et espacer les changements de plus de 10 min.');
    }
    profile.push({ time_s: start, value: before.value }, { time_s: end, value: current.value });
  }
  profile.push({ time_s: duration, value: input[input.length - 1].value });
  return { interpolation: 'linear', points: profile };
}
