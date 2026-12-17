import { describe, expect, it } from 'vitest';
import { readPair40Review } from './pair40Review';

const samePrefix = { end_s: 43_200, steps: 144, prefix: 'd'.repeat(64) };
const pair = {
  statut: 'préférence vérifiée',
  préférence: 'B',
  motif: null,
  grille_service: [29, 24],
  demande_intégrée_kg: 50_000,
  grille_debit: [29, 288],
  nominal_sha256: 'a'.repeat(64),
  journaux_sha256: { premier: 'b'.repeat(64), second: 'c'.repeat(64) },
  rejeu_concordant: true,
  points_service_verifies: 696,
  ecarts_max: { A_kg: 0, B_kg: 0, A_B_kg: 0 },
  premier_ecart_service: null,
  points_debit_verifies: 8352,
  ecarts_max_debit_kg_s: { A_kg_s: 0, B_kg_s: 0, A_B_kg_s: 0 },
  premier_ecart_debit: null,
  stock_initial_kg: 100,
  stocks_finaux_kg: { A: 110, B: 111 },
  max_debit_kg_s: { A: 0, B: 0 },
  premiers_refus: { A: {}, B: {} },
  combustible_kg: { A: [13, 15, 14], B: [8, 10, 9] },
  prefixes: { A: samePrefix, B: samePrefix },
};

function read(overrides: object = {}) {
  return readPair40Review(JSON.stringify({ ...pair, ...overrides }));
}

describe('lecture locale de la comparaison GasLib-40', () => {
  it('conserve les valeurs du document et qualifie sa conclusion de déclarative', () => {
    expect(read()).toMatchObject({
      status: 'préférence déclarée', preferred: 'B',
      measures: { demand: 50_000, opening: 100, stocks: { A: 110, B: 111 }, fuel: { B: [8, 10, 9] } },
    });
  });

  it('laisse les exports habituels à leur lecteur', () => {
    expect(readPair40Review('{"schema_version":"gazflow-export/v2","kind":"transient"}')).toBeUndefined();
  });

  it('conserve un classement ouvert avec des mesures absentes', () => {
    const report = read({
      statut: 'classement ouvert', préférence: null, motif: 'débit absent',
      points_debit_verifies: 0, premier_ecart_debit: 'débit absent',
      ecarts_max_debit_kg_s: { A_kg_s: null, B_kg_s: null, A_B_kg_s: null },
      stocks_finaux_kg: { A: null, B: 100 }, combustible_kg: { A: null, B: [8, 10, 9] },
    });
    expect(report).toMatchObject({ status: 'classement ouvert', preferred: null, reason: 'débit absent',
      measures: { flow: { checked: 0, maxima: null }, stocks: { A: null }, fuel: { A: null } } });
  });

  it('affiche un refus inexploitable sans lui attribuer de mesures', () => {
    const report = readPair40Review('{"statut":"preuve inexploitable","motif":"Deuxième journal absent."}');
    expect(report).toEqual({ status: 'preuve inexploitable', preferred: null, reason: 'Deuxième journal absent.' });
    expect(() => read({ statut: 'preuve inexploitable', motif: 'Deuxième journal absent.' })).toThrow(/refus/);
  });

  it('refuse une couverture tronquée, y compris si aucun écart maximal n’est annoncé', () => {
    expect(() => read({ points_service_verifies: 695 })).toThrow(/Couverture/);
    expect(() => read({ grille_debit: [29, 287] })).toThrow(/Grille/);
  });

  it('refuse un écart direct malgré deux écarts à la consigne individuellement tolérés', () => {
    expect(() => read({
      ecarts_max_debit_kg_s: { A_kg_s: 0.75e-8, B_kg_s: 0.75e-8, A_B_kg_s: 1.5e-8 },
    })).toThrow(/écarts incompatibles/);
  });

  it('refuse une préférence contredite par un stock, un refus ou un préfixe', () => {
    expect(() => read({ stocks_finaux_kg: { A: 110, B: 109 } })).toThrow(/Stocks/);
    expect(() => read({ premiers_refus: { A: {}, B: { station: 86_400 } } })).toThrow(/refus/);
    expect(() => read({ prefixes: { A: samePrefix, B: { ...samePrefix, prefix: 'e'.repeat(64) } } })).toThrow(/Préfixes/);
  });

  it('refuse une plage de combustible qui touche l’autre plage ou un total incohérent', () => {
    expect(() => read({ combustible_kg: { A: [13, 15, 14], B: [12, 13, 12.5] } })).toThrow(/Plages/);
    expect(() => read({ combustible_kg: { A: [13, 15, 14], B: [8, 10, 8] } })).toThrow(/Estimations/);
  });

  it('refuse les journaux dupliqués et une préférence sans rejeu concordant', () => {
    expect(() => read({ journaux_sha256: { premier: 'b'.repeat(64), second: 'b'.repeat(64) } })).toThrow(/deux passages/);
    expect(() => read({ rejeu_concordant: false })).toThrow(/Concordance/);
  });
});
