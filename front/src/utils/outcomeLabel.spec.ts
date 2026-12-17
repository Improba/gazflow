import { describe, expect, it } from 'vitest';
import { outcomeLabel } from './outcomeLabel';

const feasible = { verdict: 'feasible', replay_run_id: 'steady-1' };
const infeasible = {
  verdict: 'infeasible',
  proof_kind: 'disconnected_exit',
  reason: 'Outlet isolated',
};
const unresolved = { verdict: 'not_found', search_diagnostics: ['Search budget reached'] };

describe('résumé métier des études', () => {
  it('distingue rejeu, impossibilité prouvée et recherche indéterminée', () => {
    const label = (second: unknown) => outcomeLabel('comparison', {
      first: { outcome: feasible },
      second: { outcome: second },
    })?.lines;

    expect(label(infeasible)).toMatchObject([
      { label: 'Première nomination', value: 'Point vérifié par rejeu' },
      { label: 'Seconde nomination', detail: 'Sortie déconnectée.' },
    ]);
    expect(label(unresolved)?.[1]?.detail).toBe('Faisabilité indéterminée.');
    expect(label({ verdict: 'feasible' })?.[1]?.value).toBe('Verdict indisponible');
  });

  it('présente la fraction du nominal et conserve la preuve d’infaisabilité séparée', () => {
    const summary = outcomeLabel('capacity', {
      exit_id: 'sink-1',
      verified_fraction: 1.2,
      trials: [
        { fraction: 1.2, outcome: feasible },
        { fraction: 1.3, outcome: unresolved },
        { fraction: 1.4, outcome: infeasible },
      ],
    });

    expect(summary?.title).toBe('Capacité de la sortie sink-1');
    expect(summary?.lines.map(line => line.value.replace(/\s/g, ''))).toEqual(['120%', '140%', '1']);
  });

  it('distingue zéro vérifié et fraction absente, sans inventer de borne probante', () => {
    const label = (verified_fraction: number | null) => outcomeLabel('capacity', {
      exit_id: 'sink-1',
      verified_fraction,
      trials: [{ fraction: 0, outcome: feasible }],
    })?.lines[0]?.value;

    expect(label(0)?.replace(/\s/g, '')).toBe('0%');
    expect(label(null)).toBe('Aucune fraction vérifiée dans ce rapport');
    expect(label(1)).toBe(label(null));
  });

  it('signale un essai faisable au-delà d’un essai prouvé infaisable', () => {
    const summary = outcomeLabel('capacity', {
      verified_fraction: 1,
      trials: [
        { fraction: 0.9, outcome: infeasible },
        { fraction: 1, outcome: feasible },
      ],
    });
    expect(summary?.limit).toContain('non monotone');
  });

  it('emploie le verdict de tenue des engagements en N-1 à commandes maintenues', () => {
    const summary = outcomeLabel('contingency', {
      mode: 'fixed_controls',
      cases: [
        {
          outage: { kind: 'machine', id: 'm1', station_id: 'st1' },
          fixed_result: { status: 'converged' },
          contract_check: infeasible,
          islands: [['a'], ['b']],
        },
        {
          outage: { kind: 'pipe', id: 'p1' },
          fixed_result: { status: 'not_converged' },
          islands: [['a', 'b']],
        },
      ],
    });

    expect(summary?.lines).toMatchObject([
      {
        label: 'Machine st1 / m1',
        value: 'Infaisabilité établie dans ce scénario',
        detail: 'Sortie déconnectée. 2 zones déconnectées entre elles.',
      },
      {
        label: 'Conduite p1',
        value: 'Verdict indisponible',
        detail: 'Calcul hydraulique non convergé.',
      },
    ]);
  });

  it('emploie le résultat réajustable et signale les zones hors service', () => {
    const summary = outcomeLabel('contingency', {
      mode: 'adjustable_controls',
      cases: [{
        outage: { kind: 'valve', id: 'v1' },
        adjustable_result: { ...feasible, out_of_service: [['c']] },
        contract_check: infeasible,
        islands: [],
      }],
    });

    expect(summary?.title).toBe('Commandes réajustables');
    expect(summary?.lines[0]).toMatchObject({
      value: 'Point vérifié par rejeu',
      detail: 'Le rejeu comporte des zones hors service.',
    });
  });

  it('laisse les autres études à leur affichage existant', () => {
    expect(outcomeLabel('batch', {})).toBeUndefined();
  });
});
