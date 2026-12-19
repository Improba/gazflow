import { describe, expect, it } from 'vitest';
import type { ReservoirRun } from 'src/services/apiV2';
import { exampleReservoir, readReservoirFile, reservoirFormat, reservoirRequest, summarizeReservoir } from './reservoirStudy';

const initial = { inventory_kg: 18_000, pressure_pa_abs: 2_700_000 };
const depleted: ReservoirRun = {
  initial,
  phases: [{
    end_time_s: 4000, state: { inventory_kg: 7200, pressure_pa_abs: 1_080_000 },
    injected_kg: 8000, withdrawn_kg: 18_800, unserved_withdrawal_kg: 1200, unaccepted_injection_kg: 0,
  }],
  first_constraint: { time_s: 3600, earliest_s: 3599.95, latest_s: 3600.05, constraints: ['minimum_inventory'] },
};

const balanced: ReservoirRun = {
  initial,
  phases: [{
    end_time_s: 4000, state: initial, injected_kg: 8000, withdrawn_kg: 8000,
    unserved_withdrawal_kg: 0, unaccepted_injection_kg: 0,
  }],
  first_constraint: null,
};

describe('saisie et relecture d’une étude de réservoir', () => {
  it('conserve les valeurs du témoin et relit seulement les paramètres du dossier', () => {
    const request = exampleReservoir();
    expect(reservoirRequest(request)).toEqual(request);
    expect(readReservoirFile(JSON.stringify({ schema_version: reservoirFormat, request, result: depleted }))).toEqual(request);
    expect(() => readReservoirFile(JSON.stringify({ schema_version: 'gazflow-study/v1', request }))).toThrow('Format');
  });

  it('conserve une enveloppe intermédiaire et une coupure programmée', () => {
    const request = exampleReservoir();
    request.envelope.splice(1, 0, { inventory_kg: 10_000, max_injection_kg_s: 10, max_withdrawal_kg_s: 7 });
    request.phases.push({ duration_s: 900, injection_kg_s: 0, withdrawal_kg_s: 0 });
    expect(reservoirRequest(request)).toEqual(request);
  });

  it('refuse les champs manquants, débits négatifs et stocks hors enveloppe', () => {
    const request = exampleReservoir();
    expect(() => reservoirRequest({ ...request, volume_m3: '' })).toThrow('volume');
    expect(() => reservoirRequest({ ...request, initial_inventory_kg: 6000 })).toThrow('bornes');
    expect(() => reservoirRequest({ ...request, envelope: [...request.envelope].reverse() })).toThrow('croissant');
    expect(() => reservoirRequest({ ...request, phases: [] })).toThrow('phase');
    expect(() => reservoirRequest({ ...request, phases: [{ ...request.phases[0], withdrawal_kg_s: -1 }] })).toThrow('positif ou nul');
    expect(() => reservoirRequest({ ...request, network_id: 'inventé' })).toThrow('champs');
  });
});

describe('restitution des résultats du service', () => {
  it('présente le premier contact de stock et le déficit de R05', () => {
    expect(summarizeReservoir(depleted, 1)).toMatchObject({
      stockContact: true, contact: { time_s: 3600, earliest_s: 3599.95, latest_s: 3600.05 },
      final: { inventory_kg: 7200, pressure_pa_abs: 1_080_000 }, variation: -10_800, deficit: 1200,
    });
  });

  it('conserve l’horizon comme borne de tenue lorsqu’aucune contrainte n’est atteinte', () => {
    expect(summarizeReservoir(balanced, 1)).toMatchObject({
      stockContact: false, contact: null, variation: 0, deficit: 0, time: 4000,
    });
  });

  it('distingue un contact de débit à zéro d’une saturation de stock ou d’un déficit', () => {
    const contact: ReservoirRun['first_constraint'] = {
      time_s: 0, earliest_s: 0, latest_s: 0, constraints: ['injection_capacity'],
    };
    expect(summarizeReservoir({ ...balanced, first_constraint: contact }, 1))
      .toMatchObject({ contact, stockContact: false, deficit: 0 });
  });

  it('additionne les déficits des phases sans recalculer la trajectoire', () => {
    const result = {
      ...depleted, phases: [...depleted.phases,
        { ...depleted.phases[0], end_time_s: 5000, unserved_withdrawal_kg: 50, unaccepted_injection_kg: 90 }],
    };
    expect(summarizeReservoir(result, 2)).toMatchObject({
      time: 5000, deficit: 1250, refusedInjection: 90, contact: { time_s: 3600 },
    });
  });

  it('refuse un résultat incomplet ou dont le premier contact dépasse l’horizon', () => {
    expect(() => summarizeReservoir(depleted, 2)).toThrow('incomplet');
    expect(() => summarizeReservoir({ ...depleted, phases: [{ ...depleted.phases[0], unserved_withdrawal_kg: -1 }] }, 1))
      .toThrow('incohérent');
    expect(() => summarizeReservoir({ ...depleted, first_constraint: {
      time_s: 4100, earliest_s: 4100, latest_s: 4100, constraints: ['minimum_inventory'],
    } }, 1)).toThrow('incohérent');
  });
});
