import { describe, expect, it } from 'vitest';
import { initialNetwork } from './studyNetwork';
import type { NetworkCatalog } from 'src/services/apiV2';

const catalog: NetworkCatalog['networks'] = ['A', 'B', 'C'].map(id => ({
  id, tier: 'standard', node_count: 7, recommended_demo: id === 'B', nomination_ids: [],
}));

describe('réseau de travail', () => {
  it('respecte le lien, puis la sélection, puis la suggestion du catalogue', () => {
    expect(initialNetwork(catalog, 'C', 'A')).toBe('C');
    expect(initialNetwork(catalog, undefined, 'A')).toBe('A');
    expect(initialNetwork(catalog, undefined)).toBe('B');
    expect(initialNetwork([], undefined)).toBeUndefined();
  });
  it('ne substitue jamais un exemple à une demande introuvable ou ambiguë', () => {
    for (const id of ['absent', '', null, ['B', 'C']]) {
      expect(() => initialNetwork(catalog, id, 'A')).toThrow(/indisponible/);
    }
    expect(() => initialNetwork(catalog, undefined, 'absent')).toThrow(/indisponible/);
  });
});
