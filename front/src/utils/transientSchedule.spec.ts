import { describe, expect, it } from 'vitest';
import type { NetworkDocument } from '../services/apiV2';
import { gasDayPeriod, localCandidates, physicalTime, type GasDay } from './gasDay';
import { buildTransientRequest, copyDraft, inputDifferences, type Draft } from './transientDraft';
import {
  boundarySeries, compileSchedule, emptySchedule, profileIntegral, type ProfileDraft,
} from './transientSchedule';

const spring: GasDay = { date: '2025-03-29', cutoff: '06:00', zone: 'Europe/Paris' };
const autumn: GasDay = { date: '2025-10-25', cutoff: '06:00', zone: 'Europe/Paris' };

const network: NetworkDocument['network'] = {
  nodes: [{ id: 'source', kind: 'entry', elevation_m: 0 }, { id: 'sink', kind: 'exit', elevation_m: 0 }],
  edges: [
    { id: 'tube', kind: 'pipe', from: 'source', to: 'sink', length_m: 1000, diameter_m: 0.5, roughness_m: 0.00001 },
    { id: 'gate', kind: 'valve', from: 'source', to: 'sink' },
    { id: 'reg', kind: 'regulator', from: 'source', to: 'sink' },
  ],
};

function schedule() {
  const draft = emptySchedule();
  draft.scheduled.push(
    { key: 1, time: { local: '2025-10-26T02:30', offset: '+01:00' }, command: { element: 'gate', kind: 'open' } },
    { key: 2, time: { local: '2025-10-26T02:30', offset: '+02:00' }, command: { element: 'gate', kind: 'close' } },
  );
  draft.conditional.push({
    key: 3, id: 'pression-amont', measure: 'node_pressure', sensor: 'source', direction: 'below',
    threshold: 49, rearm: 50, delay: 50, tolerance: 10, command: { element: 'reg', kind: 'pressure', value: 42 },
  });
  return draft;
}

describe('journée gazière sur l’axe physique', () => {
  it('intègre 23 h et 25 h autour des changements du fuseau Europe/Paris', () => {
    const profile: ProfileDraft = {
      key: 1, node: 'sink', quantity: 'mass_injection_kg_s', interpolation: 'step',
      points: [{ key: 2, time: 0, value: -2 }],
    };
    for (const [day, expectedHours, start] of [
      [spring, 23, '2025-03-29T05:00:00Z'],
      [autumn, 25, '2025-10-25T04:00:00Z'],
    ] as const) {
      const period = gasDayPeriod(day);
      expect(period.origin.start_utc).toBe(start);
      expect(period.duration).toBe(expectedHours * 3600);
      expect(profileIntegral(boundarySeries(profile, period.duration, day), period.duration))
        .toBe(-2 * expectedHours * 3600);
    }
    const ramp: ProfileDraft = {
      ...profile, interpolation: 'linear',
      points: [
        { key: 3, time: 0, value: -1 },
        { key: 4, time: { local: '2025-10-26T06:00' }, value: -3 },
      ],
    };
    expect(profileIntegral(boundarySeries(ramp, 90_000, autumn), 90_000)).toBe(-180_000);
  });

  it('refuse une heure absente et exige un décalage explicite en cas de répétition', () => {
    expect(() => physicalTime({ local: '2025-03-30T02:30' }, 82_800, spring)).toThrow('absente');
    expect(() => physicalTime({ local: '2025-10-26T02:30' }, 90_000, autumn)).toThrow('répétée');
    expect(() => physicalTime({ local: '2025-10-26T02:30', offset: '+03:00' }, 90_000, autumn)).toThrow('incompatible');
    expect(localCandidates('2025-10-26T02:30', 'Europe/Paris').map(item => item.offset)).toEqual(['+02:00', '+01:00']);
    expect(() => localCandidates('2025-02-29T02:30', 'Europe/Paris')).toThrow('invalide');
    expect(() => localCandidates('2025-10-26T02:30', 'Mars/Olympus')).toThrow('inconnu');
    expect(() => gasDayPeriod({ date: '2025-10-26', cutoff: '02:30', zone: 'Europe/Paris' })).toThrow('répétée');
    expect(gasDayPeriod({ date: '2025-10-26', cutoff: '02:30', zone: 'Europe/Paris', startOffset: '+02:00' }).duration).toBe(90_000);
  });
});

describe('chronologie transitoire', () => {
  it('ordonne les deux manœuvres, transmet le seuil en SI et conserve l’origine séparée', () => {
    const draft: Draft = {
      networkId: 'witness', pressureNode: 'source', pressureBar: 50, duration: 86_400, mode: 'step',
      points: [], outputCount: 1, initialJson: '{}', profilesJson: '{}', modelJson: '',
      day: autumn, schedule: schedule(),
    };
    const request = buildTransientRequest(draft, network);
    expect(request.events).toEqual([
      { time_s: 73_800, element_id: 'gate', action: 'close' },
      { time_s: 77_400, element_id: 'gate', action: 'open' },
    ]);
    expect(request.conditional_events).toMatchObject([{
      threshold: 4.9e6, rearm_threshold: 5e6, time_tolerance_s: 10, delay_s: 50,
      action: { kind: 'regulate', element_id: 'reg', regulation: { pressure_setpoint_pa_abs: 4.2e6 } },
    }]);
    expect(request.duration_s).toBe(90_000);
    expect(request.calendar_origin?.start_utc).toBe('2025-10-25T04:00:00Z');

    const variant = copyDraft(draft);
    variant.schedule!.conditional[0].threshold = 48;
    expect(draft.schedule!.conditional[0].threshold).toBe(49);
    expect(inputDifferences(draft, variant)).toEqual(['Déclenchements conditionnels modifiés.']);
  });

  it('refuse une action incompatible, un doublon de commande et une hystérésis mal orientée', () => {
    const draft = schedule();
    draft.scheduled[0].command.element = 'tube';
    expect(() => compileSchedule(draft, network, 90_000, autumn)).toThrow('Action incompatible');
    draft.scheduled[0].command.element = 'gate';
    draft.scheduled[0].time = draft.scheduled[1].time;
    expect(() => compileSchedule(draft, network, 90_000, autumn)).toThrow('même ouvrage au même instant');
    draft.scheduled.pop();
    draft.conditional[0].rearm = 48;
    expect(() => compileSchedule(draft, network, 90_000, autumn)).toThrow('mauvais côté');
  });

  it('garde visibles les conflits avec des saisies avancées', () => {
    const draft: Draft = {
      networkId: 'witness', pressureNode: 'source', pressureBar: 50, duration: 600, mode: 'step',
      points: [], outputCount: 1, initialJson: '{}', profilesJson: '{}', modelJson: '{"events":[]}',
      day: autumn, schedule: schedule(),
    };
    expect(() => buildTransientRequest(draft, network)).toThrow('events');
    draft.modelJson = '';
    draft.demandNode = 'sink';
    draft.profilesJson = '{"mass_injection_kg_s":{"sink":{"points":[{"time_s":0,"value":-5}]}}}';
    expect(() => buildTransientRequest(draft, network)).toThrow('soutirage');
  });

  it('signe une recette avec les 21 constituants GERG et vérifie la somme', () => {
    const draft: Draft = {
      networkId: 'witness', pressureNode: 'source', pressureBar: 50, duration: 600, mode: 'step',
      points: [], outputCount: 1, initialJson: '{}', profilesJson: '{}', modelJson: '', schedule: emptySchedule(),
    };
    draft.schedule!.compositions.push({
      key: 1, node: 'source', time: 100, fractions: [
        { key: 2, component: 'CH4', percent: 90 }, { key: 3, component: 'H2', percent: 10 },
      ],
    });
    const request = buildTransientRequest(draft, network);
    const vector = request.injection_composition_knots![0].injection_composition.source;
    expect(vector).toHaveLength(21);
    expect(vector[0]).toBe(0.9);
    expect(vector[14]).toBe(0.1);
    expect(request.model_options?.quality).toBe(true);
    draft.schedule!.compositions[0].fractions[0].percent = 85;
    expect(() => buildTransientRequest(draft, network)).toThrow('100 %');
  });
});
