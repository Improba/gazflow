import type { NetworkDocument } from 'src/services/apiV2';
import { cloneNetwork, parseDraft } from './networkRevision';

export type SavedRevision = NetworkDocument & { observedAt: string };
type RevisionStorage = Pick<Storage, 'getItem' | 'setItem'>;

const key = 'gazflow.network-revisions.v1';
export const historyLimit = 8;
const maxCharacters = 1_000_000;

export function loadRevisions(storage: RevisionStorage): SavedRevision[] {
  try {
    const raw = storage.getItem(key);
    if (!raw || raw.length > maxCharacters) return [];
    const items: unknown = JSON.parse(raw);
    if (!Array.isArray(items)) return [];
    return items.slice(0, historyLimit).flatMap(item => {
      if (!item || typeof item.network_id !== 'string' || typeof item.network_sha256 !== 'string'
          || !/^[0-9a-f]{64}$/.test(item.network_sha256) || typeof item.observedAt !== 'string'
          || !Number.isFinite(Date.parse(item.observedAt))) return [];
      try {
        return [{
          network_id: item.network_id, network_sha256: item.network_sha256,
          network: parseDraft(JSON.stringify(item.network)), observedAt: item.observedAt,
        }];
      } catch {
        return [];
      }
    });
  } catch {
    return [];
  }
}

export function recordRevision(
  storage: RevisionStorage, previous: readonly SavedRevision[], document: NetworkDocument,
): { revisions: SavedRevision[]; retained: boolean } {
  const identity = (item: NetworkDocument) => JSON.stringify([item.network_id, item.network_sha256]);
  // Merge what another tab may have recorded since this editor opened.
  const existing = new Map([...previous, ...loadRevisions(storage)].map(item => [identity(item), item]));
  const revision = existing.get(identity(document))
    ?? { ...document, network: cloneNetwork(document.network), observedAt: new Date().toISOString() };
  existing.delete(identity(document));
  const recent = [...existing.values()].sort((a, b) => b.observedAt.localeCompare(a.observedAt));
  const revisions = [revision, ...recent.slice(0, historyLimit - 1)];
  const retained = JSON.stringify([revision]).length <= maxCharacters;
  if (!retained) return { revisions: [...previous], retained: false };
  try {
    // Drop the oldest local snapshots first, within one global bound across networks.
    let payload = JSON.stringify(revisions);
    while (payload.length > maxCharacters) {
      revisions.pop();
      payload = JSON.stringify(revisions);
    }
    storage.setItem(key, payload);
    return { revisions, retained: true };
  } catch {
    return { revisions, retained: false };
  }
}
