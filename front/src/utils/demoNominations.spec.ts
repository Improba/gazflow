import { describe, expect, it } from 'vitest';
import {
  DEMO_JOUR_FILENAME,
  DEMO_JOUR_LABEL,
  DEMO_JOUR_SCN_XML,
  DEMO_POINTE_FILENAME,
  DEMO_POINTE_LABEL,
  DEMO_POINTE_SCN_XML,
  demoSearchOptions,
  demoStationIds,
  nominationDisplayLabel,
} from './demoNominations';

describe('demoNominations', () => {
  it('maps demo filenames to métier labels', () => {
    expect(nominationDisplayLabel(DEMO_JOUR_FILENAME)).toBe(DEMO_JOUR_LABEL);
    expect(nominationDisplayLabel(DEMO_POINTE_FILENAME)).toBe(DEMO_POINTE_LABEL);
    expect(nominationDisplayLabel('custom.scn')).toBe('custom.scn');
    expect(nominationDisplayLabel(null)).toBe('');
  });

  it('ships two distinct .scn payloads with their pressure envelopes', () => {
    expect(DEMO_JOUR_SCN_XML).toContain('id="nomination_jour"');
    expect(DEMO_POINTE_SCN_XML).toContain('id="nomination_pointe"');
    expect(DEMO_JOUR_SCN_XML).toContain('bound="lower" value="20.0"');
    expect(DEMO_POINTE_SCN_XML).toContain('unit="barg" bound="lower" value="46.0"');
    expect(DEMO_JOUR_SCN_XML).not.toBe(DEMO_POINTE_SCN_XML);
    expect(DEMO_JOUR_SCN_XML).toContain('bound="upper" value="70.0"');
    expect(DEMO_POINTE_SCN_XML).toContain('bound="upper" value="70.0"');
    expect(DEMO_POINTE_SCN_XML).toContain('value="380.00" unit="1000m_cube_per_hour"');
  });

  it('reads compressor stations from the edges returned by the v2 network route', () => {
    const stations = demoStationIds({
      edges: [
        { id: 'CS01', kind: 'compressor_station', from: 'a', to: 'b' },
        { id: 'V', kind: 'valve', from: 'b', to: 'c' },
        { id: 'CS02', kind: 'compressor_station', from: 'c', to: 'd' },
      ],
    });
    expect(stations).toEqual(['CS01', 'CS02']);
  });

  it('offers the published command and the forced bypass of every station with a sufficient budget', () => {
    const base = { seed: 421, max_starts: 2, max_configurations: 1, mass_tolerance_kg_s: 1e-6 };
    const search = demoSearchOptions(base, ['CS01', 'CS02']);
    expect(search).toMatchObject({ seed: 421, max_starts: 2, mass_tolerance_kg_s: 1e-6, max_configurations: 4 });
    expect(Object.keys(search.alternatives ?? {})).toEqual(['CS01', 'CS02']);
    expect(search.alternatives?.CS02).toEqual([
      { id: 'default', switches: {} },
      { id: 'forced_bypass', switches: { CS02: { equipment: 'station', settings: { command: { command: 'forced_bypass' } } } } },
    ]);
    expect(demoSearchOptions({ ...base, max_configurations: 9 }, ['CS01']).max_configurations).toBe(9);
    expect(base).not.toHaveProperty('alternatives');
  });

  it('keeps the selected fuel policy when adding the demo alternatives', () => {
    const search = demoSearchOptions({
      seed: 421, max_starts: 2, max_configurations: 1, mass_tolerance_kg_s: 1e-6,
      fuel: 'anchor_covers_fuel',
    }, ['CS01']);
    expect(search.fuel).toBe('anchor_covers_fuel');
    expect(search.max_configurations).toBe(2);
  });
});
