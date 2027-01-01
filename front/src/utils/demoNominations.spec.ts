import { describe, expect, it } from 'vitest';
import {
  DEMO_JOUR_FILENAME,
  DEMO_JOUR_LABEL,
  DEMO_JOUR_SCN_XML,
  DEMO_POINTE_FILENAME,
  DEMO_POINTE_LABEL,
  DEMO_POINTE_SCN_XML,
  demoExamples, demoLabel, demoProfile, initialNomination,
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

describe('catalogue demo profile', () => {
  const ids = ['nomination_jour', 'nomination_pointe'];
  const document = { network_id: 'GasLib-11', network_sha256: 'a'.repeat(64) };
  const entry = {
    id: document.network_id, tier: 'demo' as const, node_count: 11, recommended_demo: true,
    local_catalog: true, nomination_ids: ids,
    local_nomination_sha256: { nomination_pointe: 'b'.repeat(64), nomination_jour: 'c'.repeat(64) },
    demo_profile: {
      version: 'gaslib11/v1', network_sha256: document.network_sha256, nomination_ids: ids,
      verification_pressure_node: 'entry01', verification_initial_pressure_pa_abs: 6e6,
    },
  };

  it('requires explicit current catalogue provenance even when both names match', () => {
    expect(demoProfile({ ...entry, demo_profile: undefined }, document)).toBeUndefined();
    expect(demoProfile({ ...entry, local_catalog: false }, document)).toBeUndefined();
    expect(demoProfile(entry, { ...document, network_sha256: 'd'.repeat(64) })).toBeUndefined();
    expect(demoProfile(entry, { ...document, network_id: 'copy' })).toBeUndefined();
    expect(demoProfile({ ...entry, demo_profile: { ...entry.demo_profile, version: 'unknown' } }, document)).toBeUndefined();
    expect(initialNomination(demoProfile(entry, document), ids)).toBe('nomination_pointe');
    expect(initialNomination(undefined, ids)).toBe('nomination_jour');
  });

  it('keeps a shadowing user nomination out of examples, labels and default selection', () => {
    const profile = demoProfile({ ...entry, local_nomination_sha256: { nomination_jour: 'c'.repeat(64) } }, document);
    expect(profile?.nomination_ids).toEqual(['nomination_jour']);
    expect(demoExamples(profile).map(example => example.id)).toEqual(['nomination_jour']);
    expect(demoLabel(profile, 'nomination_pointe')).toBe('nomination_pointe');
    expect(demoLabel(profile, 'nomination_jour')).toBe(DEMO_JOUR_LABEL);
    expect(initialNomination(profile, ids)).toBe('nomination_jour');
  });
});
