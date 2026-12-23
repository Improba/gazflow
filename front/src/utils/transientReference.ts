import type { ActiveDay, ActiveDayDraft } from 'src/utils/activeDay';
import type { ComparisonRun } from 'src/utils/transientComparison';
import { inputDifferences } from 'src/utils/transientDraft';

export interface TransientReference { run: ComparisonRun; draft?: ActiveDayDraft; day?: ActiveDay }

export function compareInputs(original: ActiveDayDraft, next: ActiveDayDraft, revisions: { original: string; next?: string }) {
  if (original.activeDay && next.activeDay && original.networkId === next.networkId && revisions.original === revisions.next) {
    return compareDays(original.activeDay, next.activeDay);
  }
  return inputDifferences(original, next, revisions);
}

export function compareDays(before: ActiveDay, after: ActiveDay) {
  const variantChanged = before.campaign !== after.campaign || before.variant !== after.variant;
  const precisionChanged = before.refinedSolver !== after.refinedSolver;
  if (before.fileDigest === after.fileDigest && !variantChanged && !precisionChanged) return [];
  return [
    ...(variantChanged ? [`${before.campaign} · ${before.label} → ${after.campaign} · ${after.label}`] : []),
    ...(before.fileDigest !== after.fileDigest ? ['Le fichier de consignes a changé.'] : []),
    ...(precisionChanged ? [`Tolérance relative du solveur · ${before.request.solver_options?.relative_tolerance} → ${after.request.solver_options?.relative_tolerance}`] : []),
    after.description,
  ];
}
