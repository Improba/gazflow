import { describe, expect, it } from 'vitest';
import type { NetworkDocument } from 'src/services/apiV2';
import {
  cloneNetwork, compareRevisions, diagnoseNetwork, newEdge, nextId, parseDraft, putEdge,
  putNode, removeTarget, splitPipe, type Network,
} from './networkRevision';
import { historyLimit, loadRevisions, recordRevision } from './networkRevisionHistory';

const original: Network = {
  nodes: [
    { id: 'a', kind: 'entry', elevation_m: 5, coordinates: { longitude_deg: 179, latitude_deg: 2 } },
    { id: 'b', kind: 'exit', elevation_m: 17, coordinates: { longitude_deg: -179, latitude_deg: 6 } },
  ],
  edges: [
    {
      id: 'tube', kind: 'pipe', from: 'a', to: 'b', length_m: 600, diameter_m: 0.4,
      roughness_m: 0.00005, mass_flow_bounds_kg_s: { min: -3, max: 8 },
      heat_transfer_w_m2_k: 18, pressure_max_pa_abs: 5_000_000,
    },
  ],
  gas_sources: { a: { mole_fractions: { CH4: 1 }, temperature_k: 280 } },
};

describe('édition réseau typée', () => {
  it('détecte un îlot sans référence et le corrige par un branchement', () => {
    const withNode = putNode(original, { id: 'c', kind: 'interior', elevation_m: 7 });
    expect(diagnoseNetwork(withNode, ['a']).map(issue => issue.blocking)).toEqual([true, false]);
    const repaired = putEdge(withNode, { ...newEdge('compressor_station', 'station', 'b', 'c'),
      fuel_gas_node: 'a', limits: { inlet_min_pressure_pa_abs: 3_000_000 } } as Network['edges'][number]);
    expect(diagnoseNetwork(repaired, ['a'])).toEqual([]);
    expect(repaired.gas_sources).toEqual(original.gas_sources);
    expect(repaired.edges[0]).toEqual(original.edges[0]);
    expect(() => removeTarget(repaired, { type: 'node', id: 'a' })).toThrow(/Débrancher/);
    const separated = removeTarget(repaired, { type: 'edge', id: 'station' });
    expect(diagnoseNetwork(separated, ['a'])).toEqual(diagnoseNetwork(withNode, ['a']));
    // Les instantanés précédents restent utilisables pour annuler.
    expect(original.nodes).toHaveLength(2);
    expect(repaired.edges).toHaveLength(2);
  });

  it('sépare une conduite en conservant ses références, ses attributs et sa longueur totale', () => {
    const split = splitPipe(original, 'tube', 'c', 'aval', .5);
    expect(split.nodes.at(-1)).toEqual({
      id: 'c', kind: 'interior', elevation_m: 11,
      coordinates: { longitude_deg: -180, latitude_deg: 4 },
    });
    expect(split.edges[0]).toEqual({ ...original.edges[0], to: 'c', length_m: 300 });
    expect(split.edges[1]).toEqual({ ...original.edges[0], id: 'aval', from: 'c', length_m: 300 });
    expect(split.gas_sources).toEqual(original.gas_sources);
    expect(() => splitPipe(original, 'tube', 'a', 'aval', .5)).toThrow(/déjà utilisé/);
    expect(() => splitPipe(original, 'tube', 'c', 'c', .5)).toThrow(/identifiants distincts/);
    expect(() => splitPipe(original, 'tube', 'c', 'aval', 0)).toThrow(/entre 0 et 100/);
  });

  it('signale les deux bornes de pression invalides et le contrôle de référence sans empêcher une sauvegarde topologique autrement valide', () => {
    const invalid = putNode(original, {
      ...original.nodes[0], pressure_bounds_pa_abs: { min: 6_000_000, max: 0 },
    });
    expect(diagnoseNetwork(invalid, []).map(issue => issue.message)).toEqual([
      'Pression nodale : saisir des pressions absolues strictement positives.',
      'Pression nodale : la borne basse dépasse la borne haute.',
      'Composante sans référence de pression choisie (a et 1 autre(s) nœud(s)).',
    ]);
    expect(diagnoseNetwork(original, []).every(issue => !issue.blocking)).toBe(true);
    expect(nextId(original, 'tube')).toBe('tube-1');
    expect(() => putEdge(original, newEdge('valve', 'essai', 'a', 'a'))).toThrow(/distincts/);
  });

  it('préserve les fiches machine et distingue un changement d’attribut de calcul', () => {
    const station = {
      id: 'station', kind: 'compressor_station', from: 'a', to: 'b',
      equipment: { compressors: [], drives: [], configurations: [], recycle_installed: true },
      fuel_gas_node: 'a',
    } satisfies Network['edges'][number];
    const before = putEdge(original, station);
    const after = putEdge(before, { ...station, limits: { outlet_max_pressure_pa_abs: 9_000_000 } });
    expect(after.edges[1]).toEqual({ ...station, limits: { outlet_max_pressure_pa_abs: 9_000_000 } });
    expect(compareRevisions(before, after)).toEqual([
      { key: 'Ouvrage:station', type: 'Ouvrage', id: 'station', change: 'Modifié', fields: ['limits'] },
    ]);
    expect(compareRevisions(before, parseDraft(JSON.stringify(before)))).toEqual([]);
    expect(compareRevisions(original, putNode(original, {
      ...original.nodes[0], pressure_bounds_pa_abs: undefined,
    }))).toEqual([]);
    expect(() => parseDraft('{"nodes":[null],"edges":[]}')).toThrow(/réseau typé/);
  });
});

describe('historique local des révisions', () => {
  const snapshot = (rev: number, network = original): NetworkDocument => ({
    network_id: 'démo', network_sha256: rev.toString(16).padStart(64, '0'), network,
  });

  it('rouvre une révision complète après relance et borne la liste', () => {
    let payload: string | null = null;
    const storage = {
      getItem: () => payload,
      setItem: (_: string, value: string) => { payload = value; },
    };
    for (let i = 0; i <= historyLimit + 1; i++) {
      const current = snapshot(i, { ...original, nodes: [{ ...original.nodes[0], elevation_m: i }, original.nodes[1]] });
      expect(recordRevision(storage, loadRevisions(storage), current).retained).toBe(true);
    }
    const reopened = loadRevisions(storage);
    expect(reopened).toHaveLength(historyLimit);
    expect(reopened[0].network_sha256).toBe(snapshot(historyLimit + 1).network_sha256);
    expect(reopened[0].network.nodes[0].elevation_m).toBe(historyLimit + 1);
    expect(reopened[0].network.edges).toEqual(original.edges);
    expect(reopened[0].network.gas_sources).toEqual(original.gas_sources);
    const draft = cloneNetwork(reopened[0].network);
    draft.nodes[0].elevation_m = 123;
    expect(loadRevisions(storage)[0].network.nodes[0].elevation_m).toBe(historyLimit + 1);
  });

  it('signale un stockage inaccessible sans perdre les instantanés en mémoire', () => {
    const storage = {
      getItem: () => 'invalide',
      setItem: () => { throw new Error('quota dépassé'); },
    };
    expect(loadRevisions(storage)).toEqual([]);
    const recorded = recordRevision(storage, [], snapshot(1));
    expect(recorded.retained).toBe(false);
    expect(recorded.revisions[0].network).toEqual(original);
  });
});
