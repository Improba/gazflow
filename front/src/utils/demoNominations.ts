/** Jeu démo nomination (GasLib-11). XML Improba, pas l'archive GasLib. */
import dayNominationXml from '../fixtures/gaslib11/nomination-jour.scn?raw';
import peakNominationXml from '../fixtures/gaslib11/nomination-pointe.scn?raw';

import type { NetworkDocument, NovaRequest } from 'src/services/apiV2';

export const DEMO_NETWORK_ID = 'GasLib-11';

export const DEMO_JOUR_FILENAME = 'nomination-jour.scn';
export const DEMO_POINTE_FILENAME = 'nomination-pointe.scn';

export const DEMO_JOUR_LABEL = 'Nomination du jour';
export const DEMO_POINTE_LABEL = 'Nomination de pointe';

/** Débits modérés et bornes de pression larges. */
export const DEMO_JOUR_SCN_XML = dayNominationXml;

/** Débits élevés (compression nécessaire) et pression minimale de 46 barg à exit01. */
export const DEMO_POINTE_SCN_XML = peakNominationXml;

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
