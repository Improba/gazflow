import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { hydrateReasonLabels, readHydratesProfile } from './hydratesProfile';

const example = readFileSync(new URL('../../../docs/science/validation/hydrates-e08/profil.json', import.meta.url), 'utf8');
const segment = {
  from_m: 0, to_m: 10, pressure_pa_abs: 5_500_000, temperature_k: 279,
  free_water: 'condensation_possible', hydrate: 'possible', reason: null,
};
const pipe = { id: 'A', length_m: 10, segments: [segment] };
const profile = {
  schema_version: 'gazflow-hydrates-profile/v1', study: 'Étude témoin', time_utc: '2028-02-29T23:59:59Z',
  input_sha256: 'a'.repeat(64), model: 'gazflow-e08-srd156-v1', pipes: [pipe],
};

function read(overrides: object = {}) {
  return readHydratesProfile(JSON.stringify({ ...profile, ...overrides }));
}

function readSegment(overrides: object) {
  return read({ pipes: [{ ...pipe, segments: [{ ...segment, ...overrides }] }] });
}

describe('lecture locale d’un profil R23', () => {
  it('lit le rapport produit par la CLI et conserve ses six états locaux', () => {
    const report = readHydratesProfile(example);
    expect(report?.time_utc).toBe('2026-01-15T12:00:00Z');
    expect(report?.pipes[0]?.segments.map(row => [row.from_m, row.hydrate, row.reason])).toEqual([
      [0, 'above_boundary', null],
      [4000, 'indeterminate', 'hydrate_boundary_overlap'],
      [8000, 'possible', null],
      [12000, 'indeterminate', 'conflicting_reference'],
      [15000, 'indeterminate', 'missing_humidity'],
      [17000, 'indeterminate', 'missing_state'],
    ]);
    expect(report?.pipes[0]?.segments.at(-1)).toMatchObject({ pressure_pa_abs: null, temperature_k: null, to_m: 20000 });
  });

  it('laisse passer les autres archives JSON et refuse un JSON mal formé', () => {
    expect(readHydratesProfile('{"schema_version":"gazflow-export/v2"}')).toBeUndefined();
    expect(readHydratesProfile('{"statut":"classement ouvert"}')).toBeUndefined();
    expect(() => readHydratesProfile(example.slice(0, -4))).toThrow(/JSON invalide/);
  });

  it.each([
    [{ schema_version: 'gazflow-hydrates-profile/v2', model: 'gazflow-e08-v2' }, /Version/],
    [{ schema_version: undefined }, /Version/],
    [{ extra: true }, /Champs/],
    [{ model: 'autre' }, /modèle/],
    [{ study: '   ' }, /Nom/],
    [{ study: 'Étude\n' }, /Nom/],
    [{ study: 'a'.repeat(121) }, /Nom/],
    [{ input_sha256: 'F'.repeat(64) }, /Empreinte/],
    [{ input_sha256: 'f'.repeat(64) + '\n' }, /Empreinte/],
    [{ time_utc: '2026-02-29T12:00:00Z' }, /Instant/],
    [{ time_utc: '2026-01-15T24:00:00Z' }, /Instant/],
    [{ time_utc: '2026-01-15T12:00:00.000Z' }, /Instant/],
    [{ time_utc: '2026-01-15T12:00:00+00:00' }, /Instant/],
    [{ pipes: [] }, /conduites/],
  ] as const)('refuse les champs du rapport invalides %j', (overrides, message) => {
    expect(() => read(overrides)).toThrow(message);
  });

  it('accepte les bornes de taille des textes et une date bissextile canonique', () => {
    expect(read({ study: 'é'.repeat(120), pipes: [{ ...pipe, id: '🚦'.repeat(40) }] })?.time_utc)
      .toBe(profile.time_utc);
    expect(() => read({ pipes: [{ ...pipe, id: '🚦'.repeat(41) }] })).toThrow(/Identifiant/);
  });

  it.each([
    { id: 'A ' }, { id: 'A\u0000' }, { length_m: -10 }, { length_m: 2 ** 54 }, { segments: [] }, { unknown: 1 },
  ])('refuse les conduites invalides %j', overrides => {
    expect(() => read({ pipes: [{ ...pipe, ...overrides }] })).toThrow(/Conduite 1/);
  });

  it('refuse une conduite dupliquée', () => {
    expect(() => read({ pipes: [pipe, pipe] })).toThrow(/identifiant.+en double/i);
  });

  it.each([
    { from_m: 4.999 }, { from_m: 5.001 }, { to_m: 5 }, { to_m: 11 }, { to_m: 9.999 },
    { to_m: '10' }, { to_m: undefined },
  ])('refuse une couverture incohérente %j', overrides => {
    const first = { ...segment, to_m: 5 };
    const second = { ...segment, from_m: 5, ...overrides };
    expect(() => read({ pipes: [{ ...pipe, segments: [first, second] }] })).toThrow(/Bornes|couvrent|Champs/);
  });

  it.each([
    { from_m: 0.0001 }, { from_m: '0' }, { pressure_pa_abs: 0 }, { pressure_pa_abs: null },
    { temperature_k: -1 }, { temperature_k: 1e20 }, { pressure_pa_abs: '5500000' },
    { reason: 'constructor' }, { reason: 'autre' }, { reason: '' }, { hydrate: 'safe' },
    { free_water: 'indeterminate' }, { free_water: 'above_dew_point' }, { hydrate: 'indeterminate' },
    { reason: 'missing_humidity' }, { extra: 'inconnu' },
    { reason: 'missing_state', free_water: 'indeterminate', hydrate: 'indeterminate', pressure_pa_abs: null },
    { reason: 'missing_humidity', free_water: 'indeterminate', hydrate: 'indeterminate', pressure_pa_abs: null, temperature_k: null },
  ])('refuse un tronçon invalide %j', overrides => {
    expect(() => readSegment(overrides)).toThrow(/Tronçon 1/);
  });

  it('accepte les motifs de refus connus et l’eau libre possible à la frontière', () => {
    for (const reason of Object.keys(hydrateReasonLabels)) {
      const measurement = reason === 'missing_state' ? { pressure_pa_abs: null, temperature_k: null } : {};
      const free_water = reason === 'hydrate_boundary_overlap' ? 'condensation_possible' : 'indeterminate';
      expect(readSegment({ ...measurement, reason, free_water, hydrate: 'indeterminate' })?.pipes[0]?.segments[0]?.reason)
        .toBe(reason);
    }
    expect(readSegment({ hydrate: 'above_boundary' })?.pipes[0]?.segments[0]?.free_water).toBe('condensation_possible');
    expect(() => readSegment({ hydrate: 'indeterminate', free_water: 'indeterminate', reason: 'hydrate_boundary_overlap' }))
      .toThrow(/incompatibles/);
  });

  it('limite à 1 000 tronçons cumulés sur plusieurs conduites', () => {
    const segments = Array.from({ length: 999 }, (_, offset) => ({ ...segment, from_m: offset, to_m: offset + 1 }));
    const longPipe = { ...pipe, id: 'B', segments, length_m: 999 };
    expect(read({ pipes: [pipe, longPipe] })?.pipes[1]?.segments).toHaveLength(999);
    expect(() => read({ pipes: [pipe, longPipe, { ...pipe, id: 'C' }] })).toThrow(/limite de 1 000/);
  });
});
