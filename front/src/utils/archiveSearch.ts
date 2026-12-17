import type { RunSummary } from 'src/services/apiV2';
import { statusLabel, studyLabel } from './studyLabels';

type SearchEntry = Pick<RunSummary, 'kind' | 'status' | 'network_id' | 'run_id'>;

/** Leave historic identifiers unchanged. */
export function compactStudyId(id: string): string {
  return id.replace(/-([0-9a-f]{6})[0-9a-f]{20}([0-9a-f]{6})$/i, '-$1…$2');
}

function normalizeSearch(value: string): string {
  return value.normalize('NFD').replace(/\p{M}/gu, '').replace(/\.{3}/g, '…').toLocaleLowerCase('fr');
}

export function filterArchiveStudies<T extends SearchEntry>(recent: readonly T[], query: string): readonly T[] {
  const terms = normalizeSearch(query).split(/\s+/).filter(Boolean);
  if (!terms.length) return recent;
  return recent.filter(entry => {
    const text = normalizeSearch([
      studyLabel(entry.kind), statusLabel(entry.status), entry.network_id, entry.run_id, compactStudyId(entry.run_id),
    ].join(' '));
    return terms.every(term => text.includes(term));
  });
}
