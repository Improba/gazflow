import { describe, expect, it } from 'vitest';
import { compactStudyId, filterArchiveStudies } from './archiveSearch';

const firstId = 'nova-1cfa4b3bb76dbfe5c6eb127288097d9e';
const secondId = `nova-1cfa4b${'0'.repeat(20)}097d9e`;
const studies = [
  { run_id: firstId, kind: 'nova', network_id: 'GasLib-11', status: 'completed' },
  { run_id: secondId, kind: 'nova', network_id: 'GasLib-40', status: 'completed' },
  { run_id: 'historique-11', kind: 'steady', network_id: 'GasLib-11', status: 'converged' },
] as const;

describe('repères des archives', () => {
  it('abrège le format du serveur seulement', () => {
    expect(compactStudyId(firstId)).toBe('nova-1cfa4b…097d9e');
    expect(compactStudyId('historique-11')).toBe('historique-11');
  });

  it('retrouve tout fragment de l’identifiant intégral', () => {
    expect(filterArchiveStudies(studies, firstId)).toEqual([studies[0]]);
    expect(filterArchiveStudies(studies, 'dbfe5c6')).toEqual([studies[0]]);
  });

  it('garde tous les résultats d’un repère abrégé partagé', () => {
    expect(filterArchiveStudies(studies, 'NOVA-1CFA4B…097D9E')).toEqual(studies.slice(0, 2));
    expect(filterArchiveStudies(studies, 'nova-1cfa4b...097d9e gaslib-40')).toEqual([studies[1]]);
  });

  it('conserve les recherches combinées par réseau, type et état sans accents', () => {
    expect(filterArchiveStudies(studies, 'gaslib-11 stationnaire converge')).toEqual([studies[2]]);
    expect(filterArchiveStudies(studies, '   ')).toBe(studies);
    expect(filterArchiveStudies(studies, 'introuvable')).toEqual([]);
  });
});
