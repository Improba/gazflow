import type { RunSummary } from 'src/services/apiV2';

export const presets = [
  { label: 'Gaz H', value: 'gaz_h' },
  { label: 'Gaz B', value: 'gaz_b' },
  { label: 'G20, méthane pur', value: 'g20_nominal' },
  { label: 'G25', value: 'g25' },
];

export function nominationLabel(id: string): string {
  if (id === 'nomination_jour') return 'Nomination du jour';
  if (id === 'nomination_pointe') return 'Nomination de pointe';
  if (id === 'GasLib_11_scenario') return 'Scénario GasLib-11';
  return id;
}

const studyLabels: Record<RunSummary['kind'], string> = {
  steady: 'Calcul stationnaire',
  transient: 'Calcul transitoire',
  nova: 'Validation de nomination',
  capacity: 'Capacité par sortie',
  comparison: 'Comparaison de nominations',
  n_minus_one: 'Indisponibilités N-1',
  calibration: 'Calibration',
};

export function studyLabel(kind: RunSummary['kind']): string {
  return studyLabels[kind] ?? 'Étude archivée';
}

export function statusLabel(status: string): string {
  switch (status) {
    case 'converged': return 'Calcul convergé';
    case 'completed': return 'Calcul terminé';
    case 'not_converged': return 'Non convergé';
    case 'ill_posed': return 'Problème mal posé';
    default: return 'État non reconnu';
  }
}
