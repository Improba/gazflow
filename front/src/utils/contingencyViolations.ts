import type { ContingencyResult, PressureViolation } from 'src/services/api';
import { isUnresolvedSimulation } from './simulationStatus';

/** Vue minimale d'un cas N-1 : suffisant pour établir son statut. */
export interface ContingencyOutcomeLike {
  converged: boolean;
  violations?: PressureViolation[];
  solver_result?: ContingencyResult['solver_result'];
}

/**
 * Violations d'un cas N-1, liste vide comprise.
 *
 * Le champ peut être absent du JSON (le backend a longtemps omis les vecteurs vides, et
 * les rapports déjà exportés le sont sans). Un déréférencement direct levait une
 * `TypeError` dans un `computed` du bandeau d'étude, ce qui avortait la mise à jour de
 * toute la page : l'analyse restait indéfiniment « en cours » à l'écran.
 */
export function violationsOf(result: ContingencyOutcomeLike): PressureViolation[] {
  return result.violations ?? [];
}

export function isUnresolvedCase(result: ContingencyOutcomeLike): boolean {
  return !result.converged || (result.solver_result != null && isUnresolvedSimulation(result.solver_result));
}

/** Cas rouge : régime résolu avec au moins un point de livraison sous sa borne. */
export function isRedCase(result: ContingencyOutcomeLike): boolean {
  return !isUnresolvedCase(result) && violationsOf(result).length > 0;
}

/** Cas vert : régime résolu et toutes les bornes tenues. */
export function isGreenCase(result: ContingencyOutcomeLike): boolean {
  return !isUnresolvedCase(result) && violationsOf(result).length === 0;
}
