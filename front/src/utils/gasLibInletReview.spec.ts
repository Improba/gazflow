import { describe, expect, it } from 'vitest';
import { makePressureReview, restorePressureReview, type PressureReviewPreview } from './gasLibInletReview';

function preview(): PressureReviewPreview {
  return {
    fingerprint: 'a'.repeat(64),
    rows: [
      { object: 'regulator', from: 'a', to: 'b', original: '0.0', source: '' },
      { object: 'compressor', from: 'b', to: 'c', original: '0.0', source: '' },
    ],
  };
}

describe('revue GasLib des minima d’entrée', () => {
  it('exige chaque décision et sa source et conserve la borne absolue choisie', () => {
    const form = preview();
    const [valve, compressor] = form.rows;
    expect(makePressureReview(form, 101325)).toBeUndefined();
    valve.kind = 'zero_gauge';
    valve.source = 'Interprétation confirmée dans le dossier';
    compressor.kind = 'corrected_absolute';
    compressor.minimum = 95000;
    expect(makePressureReview(form, 101325)).toBeUndefined();
    compressor.source = 'Consigne contractuelle';
    expect(makePressureReview(form, 101325)).toBeUndefined();
    compressor.minimum = 125000;
    const review = makePressureReview(form, 101325)!;
    expect(review.decisions[0].interpretation).toEqual({ kind: 'zero_gauge' });
    expect(review.decisions[1].interpretation).toEqual({ kind: 'corrected_absolute', minimum_pa_abs: 125000 });
    expect(restorePressureReview(preview(), review)).toEqual({ preview: form, atmosphere: 101325 });
  });

  it('refuse une autre topologie ou une revue avec décision dupliquée', () => {
    const form = preview();
    for (const row of form.rows) {
      row.kind = 'zero_gauge';
      row.source = 'Hypothèse explicite de recette';
    }
    const review = makePressureReview(form, 101325)!;
    expect(() => restorePressureReview(preview(), { ...review, net_sha256: 'b'.repeat(64) })).toThrow('autre empreinte');
    expect(() => restorePressureReview(preview(), { ...review, decisions: [review.decisions[0], review.decisions[0]] })).toThrow('une seule fois');
  });
});
