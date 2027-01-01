/** Jeu démo nomination (GasLib-11). XML Improba, pas l'archive GasLib. */
import dayNominationXml from '../fixtures/gaslib11/nomination-jour.scn?raw';
import peakNominationXml from '../fixtures/gaslib11/nomination-pointe.scn?raw';

import type { NetworkCatalog, NetworkDocument, NovaRequest } from 'src/services/apiV2';

export const DEMO_NETWORK_ID = 'GasLib-11';

export const DEMO_JOUR_FILENAME = 'nomination-jour.scn';
export const DEMO_POINTE_FILENAME = 'nomination-pointe.scn';

export const DEMO_JOUR_LABEL = 'Nomination du jour';
export const DEMO_POINTE_LABEL = 'Nomination de pointe';

/** Débits modérés et bornes de pression larges. */
export const DEMO_JOUR_SCN_XML = dayNominationXml;

/** Débits élevés (compression nécessaire) et pression minimale de 46 barg à exit01. */
export const DEMO_POINTE_SCN_XML = peakNominationXml;

type CatalogueEntry = NetworkCatalog['networks'][number];
export type DemoProfile = CatalogueEntry['demo_profile'];

const day = 'nomination_jour';
const peak = 'nomination_pointe';
const labels = new Map([
  [day, DEMO_JOUR_LABEL],
  [peak, DEMO_POINTE_LABEL],
  ['GasLib_11_scenario', 'Scénario GasLib-11'],
]);

/** Use only the server's explicit profile for this loaded revision and local nominations. */
export function demoProfile(entry?: CatalogueEntry, document?: Pick<NetworkDocument, 'network_id' | 'network_sha256'>): DemoProfile {
  const profile = entry?.demo_profile;
  const hashes = entry?.local_nomination_sha256;
  if (!entry?.local_catalog || !hashes || !profile || profile.version !== 'gaslib11/v1' ||
      document?.network_id !== entry.id || document.network_sha256 !== profile.network_sha256) return;
  const ids = profile.nomination_ids.filter(id =>
    entry.nomination_ids.includes(id) && Object.hasOwn(hashes, id) && !!hashes[id]);
  return ids.length ? { ...profile, nomination_ids: ids } : undefined;
}

export function demoLabel(profile: DemoProfile, id: string): string {
  return profile?.nomination_ids.includes(id) ? labels.get(id) ?? id : id;
}

export function demoExamples(profile: DemoProfile) {
  return [
    { id: day, label: 'Charger le jour' },
    { id: peak, label: 'Charger la pointe' },
  ].filter(item => profile?.nomination_ids.includes(item.id));
}

export function initialNomination(profile: DemoProfile, ids: string[]): string | undefined {
  return profile?.nomination_ids.includes(peak) ? peak : ids[0];
}

export type SearchOptions = NovaRequest['search'];

export function demoStationIds(network: Pick<NetworkDocument['network'], 'edges'>): string[] {
  return network.edges.filter(edge => edge.kind === 'compressor_station').map(edge => edge.id);
}

/**
 * Options de recherche des démos GasLib-11. Chaque station propose sa commande publiée
 * (« default » : aucun changement) et le by-pass forcé ; le budget couvre toutes les
 * combinaisons. La démo du jour n'a de point vérifié qu'avec les deux stations en by-pass.
 */
export function demoSearchOptions(base: SearchOptions, stationIds: string[]): SearchOptions {
  const alternatives: NonNullable<SearchOptions['alternatives']> = {};
  for (const id of stationIds) {
    alternatives[id] = [
      { id: 'default', switches: {} },
      { id: 'forced_bypass', switches: { [id]: { equipment: 'station', settings: { command: { command: 'forced_bypass' } } } } },
    ];
  }
  return {
    ...base,
    alternatives,
    max_configurations: Math.max(base.max_configurations, 2 ** stationIds.length),
  };
}

const FILENAME_LABELS: Record<string, string> = {
  [DEMO_JOUR_FILENAME]: DEMO_JOUR_LABEL,
  [DEMO_POINTE_FILENAME]: DEMO_POINTE_LABEL,
};

export function nominationDisplayLabel(filename: string | null | undefined): string {
  if (!filename) {
    return '';
  }
  return FILENAME_LABELS[filename] ?? filename;
}
