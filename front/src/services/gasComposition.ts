/** Compositions de gaz de référence et leur contrôle côté client. */
import type { GasCompositionDto } from './apiTypes';

/** Doit rester aligné sur `GasComposition::pure_ch4()` et `docs/contracts/gas-presets.json`. */
export const PURE_CH4: GasCompositionDto = {
  ch4: 1,
  c2h6: 0,
  co2: 0,
  n2: 0,
  h2: 0,
};

export const G20_NOMINAL: GasCompositionDto = { ...PURE_CH4 };

/** Préréglage EN 437. Doit rester aligné sur le contrat des préréglages. */
export const G25: GasCompositionDto = { ...PURE_CH4, ch4: 0.86, n2: 0.14 };

/** Retourne un message d'erreur si la composition est invalide côté client. */
export function validateGasComposition(composition: GasCompositionDto): string | null {
  const entries: Array<[keyof GasCompositionDto, number]> = [
    ['ch4', composition.ch4],
    ['c2h6', composition.c2h6],
    ['co2', composition.co2],
    ['n2', composition.n2],
    ['h2', composition.h2],
  ];
  for (const [key, value] of entries) {
    if (!Number.isFinite(value) || value < 0 || value > 1) {
      return `Fraction ${key} invalide (${value})`;
    }
  }
  const sum = entries.reduce((acc, [, value]) => acc + value, 0);
  if (Math.abs(sum - 1) > 1e-12) {
    return `Les fractions doivent sommer à 1 (actuel : ${sum})`;
  }
  return null;
}
