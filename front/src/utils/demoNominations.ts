/** Jeu démo nomination (GasLib-11). XML Improba, pas l'archive GasLib. */
import dayNominationXml from '../fixtures/gaslib11/nomination-jour.scn?raw';
import peakNominationXml from '../fixtures/gaslib11/nomination-pointe.scn?raw';

export const DEMO_NETWORK_ID = 'GasLib-11';

export const DEMO_JOUR_FILENAME = 'nomination-jour.scn';
export const DEMO_POINTE_FILENAME = 'nomination-pointe.scn';

export const DEMO_JOUR_LABEL = 'Nomination du jour';
export const DEMO_POINTE_LABEL = 'Nomination de pointe';

/** Bornes larges : la tenue pression doit passer. */
export const DEMO_JOUR_SCN_XML = dayNominationXml;

/** Borne basse serrée sur exit01 : déficit contractuel attendu après chute de ligne. */
export const DEMO_POINTE_SCN_XML = peakNominationXml;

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
