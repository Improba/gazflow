import type { BalanceSummary } from '../services/apiV2';
import type { ComparisonRun } from './transientComparison';

// Small time windows and pressure differences must not round to zero.
const significant = new Intl.NumberFormat('fr-FR', { maximumSignificantDigits: 12 });
export const resolutionValue = significant.format;

function sampling(run: ComparisonRun, summary: BalanceSummary) {
  const { accepted_steps: count, initial_time_s: start, last_accepted_time_s: end } = summary;
  if (!Number.isSafeInteger(count) || count <= 0 || count < run.steps.length ||
      !Number.isFinite(start) || end == null || !Number.isFinite(end) || end <= start ||
      (run.acceptedCount != null && run.acceptedCount !== count) ||
      (run.lastAcceptedTime !== undefined && run.lastAcceptedTime !== end)) return;
  let previous = start;
  let longest = 0;
  let from = start;
  for (const { time_s: time } of run.steps) {
    if (!Number.isFinite(time) || time <= previous || time > end) return;
    if (time - previous > longest) {
      longest = time - previous;
      from = previous;
    }
    previous = time;
  }
  if (count === run.steps.length && previous !== end) return;
  const omitted = count - run.steps.length;
  return { omitted, longest: omitted ? undefined : { seconds: longest, from } };
}

// Compare each recorded network extremum with the published range at that same node.
function pressureGaps(run: ComparisonRun, summary: BalanceSummary) {
  const observations = summary.accepted.node_pressure_pa_abs;
  const { complete, partial, missing } = observations.coverage;
  if (complete !== summary.accepted_steps || partial !== 0 || missing !== 0 || !run.steps.length) return;
  const gaps = [];
  for (const kind of ['min', 'max'] as const) {
    const point = observations[kind];
    if (!point || !Number.isFinite(point.time_s) || point.time_s <= summary.initial_time_s ||
        summary.last_accepted_time_s == null || point.time_s > summary.last_accepted_time_s ||
        !Number.isFinite(point.value) ||
        typeof point.location !== 'object' || !point.location || !('node' in point.location)) return;
    const node = point.location.node;
    if (run.steps.some(step => step.time_s === point.time_s)) continue;
    let published = kind === 'max' ? -Infinity : Infinity;
    for (const step of run.steps) {
      const value = step.pressure_pa_abs[node];
      if (!Number.isFinite(value)) return;
      published = Math[kind](published, value);
    }
    const gap = kind === 'max' ? point.value - published : published - point.value;
    if (gap < 0) return;
    if (gap > 0) gaps.push({ kind, node, time: point.time_s, gap });
  }
  return gaps;
}

type Interval = NonNullable<ComparisonRun['monitoring']>['unresolved_intervals'][number];

function advice(run: ComparisonRun, samplingKnown: boolean, first?: Interval) {
  const summary = run.summary;
  if (run.status === 'stream_interrupted') return 'Fin du calcul inconnue. Rechercher cette exécution dans les archives avant de relancer.';
  if (run.status === 'ill_posed') return 'Vérifier la topologie, les conditions aux limites et les consignes signalées avant de relancer.';
  if ((summary?.accepted_steps ?? run.acceptedCount) === 0) return 'Vérifier l’état initial et la compatibilité du premier pas avec le maillage.';
  if (run.status !== 'converged') return 'Ne pas extrapoler les résultats. Examiner le motif de l’arrêt et les consignes au dernier pas accepté.';
  if (!samplingKnown || !summary || summary.last_accepted_time_s !== summary.requested_end_s) {
    return 'Couverture à confirmer. Vérifier le bilan complet avant de comparer les résultats.';
  }
  if (first?.reason === 'missing_observation') return 'Vérifier la mesure manquante avant de conclure sur le franchissement du seuil.';
  if (run.monitoring?.status === 'unresolved') return 'Tester un pas plus court sur l’intervalle avant de conclure sur la bascule.';
  return 'Comparer le pic avec un second calcul à pas plus court autour de la manœuvre et à maillage compatible (« Raffinement local »).';
}

export function transientResolution(run: ComparisonRun) {
  const sample = run.summary && sampling(run, run.summary);
  const gaps = sample?.omitted && run.summary ? pressureGaps(run, run.summary) : [];
  const intervals = run.monitoring?.unresolved_intervals ?? [];
  const first = intervals.reduce<Interval | undefined>((earliest, item) =>
    !earliest || item.start_time_s < earliest.start_time_s ? item : earliest, undefined);
  return { sample, gaps, first, advice: advice(run, !!sample, first) };
}
