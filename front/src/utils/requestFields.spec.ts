import { describe, expect, it } from 'vitest';
import type { components } from '../services/apiV2.generated';
import {
  availableOutages, basicSearch, inputScale, isInlineNomination, nominationIssue, readField, readOutages,
  representable, updateControlMode, updateField, validSearch,
} from './requestFields';

describe('champs des requêtes d’étude', () => {
  it('exprime les pressions absolues en bar et conserve les unités des autres champs', () => {
    expect(60 * inputScale(['first', 'verification_initial_pressure_pa_abs'])).toBe(6e6);
    expect(6.11e6 / inputScale(['fixed_conditions', 'pressure_pa_abs', 'n1'])).toBe(61.1);
    expect(inputScale(['fixed_conditions', 'mass_injection_kg_s', 'pressure_pa_abs'])).toBe(1);
    expect(inputScale(['maximum_fraction'])).toBe(1);
  });
  it('conserve les contrôles avancés et les autres branches lors d’une modification ou suppression', () => {
    const source = {
      first: { nomination_id: 'jour', controls: { regulation: { r1: { command: 'forced_open' } } } },
      second: { boundaries: { n: { mass_injection_kg_s: -2 } } },
      search: { ...basicSearch, alternatives: { station: [{ id: 'm1', switches: {} }] } },
    };
    const next = updateField(source, ['search', 'max_starts'], 5);
    expect(next).toEqual({ ...source, search: { ...source.search, max_starts: 5 } });
    expect(updateField(next, ['first', 'nomination_id'], 'pointe')).toEqual({
      ...next, first: { ...source.first, nomination_id: 'pointe' },
    });
    expect(readField(updateField(next, ['search', 'max_starts'], undefined), ['search', 'max_starts'])).toBeUndefined();
    expect(source.search.max_starts).toBe(2);
    expect(() => updateField({ first: [] }, ['first', 'nomination_id'], 'pointe')).toThrow(/structure/);
    const edited = updateField({}, ['fixed_conditions', 'mass_injection_kg_s', '__proto__'], -1);
    expect(readField(edited, ['fixed_conditions', 'mass_injection_kg_s', '__proto__'])).toBe(-1);
    expect(Object.getPrototypeOf(edited)).toBe(Object.prototype);
  });

  it('change de mode seulement si les réglages retirés sont les valeurs par défaut', () => {
    const initial = { mode: 'fixed_controls', fixed_conditions: { pressure_pa_abs: {}, stations: {} }, outages: [] };
    const adjustable = updateControlMode(initial, 'adjustable_controls');
    expect(adjustable).toEqual({ mode: 'adjustable_controls', search: basicSearch, outages: [] });
    expect(updateControlMode(adjustable, 'fixed_controls')).toEqual({
      mode: 'fixed_controls', fixed_conditions: { pressure_pa_abs: {} }, outages: [],
    });
    expect(() => updateControlMode({ ...initial, fixed_conditions: { pressure_pa_abs: { a: 6e6 } } }, 'adjustable_controls'))
      .toThrow(/JSON/);
    expect(() => updateControlMode({ ...adjustable, search: { ...basicSearch, fuel: 'anchor_covers_fuel' } }, 'fixed_controls'))
      .toThrow(/JSON/);
  });

  it('associe les indisponibilités au type API et distingue les homonymes de machine', () => {
    const link = { from: 'a', to: 'b' };
    const equipment = {
      recycle_installed: false, drives: [], configurations: [],
      compressors: [{ kind: 'piston', id: 'm', drive_id: 'd', speed_bounds_per_s: {},
        operating_volume_m3: 1, max_torque_nm: 1 }],
    } satisfies components['schemas']['StationEquipment'];
    const network = {
      nodes: [{ id: 'a', kind: 'entry', elevation_m: 0 }, { id: 'b', kind: 'exit', elevation_m: 0 }],
      edges: [{ ...link, kind: 'short_pipe', id: 'p' }, { ...link, kind: 'check_valve', id: 'v' },
        { ...link, kind: 'regulator', id: 'r' }, { ...link, kind: 'resistor', id: 'd', resistance: { model: 'fixed_loss', pressure_loss_pa: 1 } },
        { ...link, kind: 'compressor_station', id: 's1', equipment }, { ...link, kind: 'compressor_station', id: 's2', equipment }],
    } satisfies components['schemas']['Network'];
    const options = availableOutages(network);
    expect(options.map(item => item.outage)).toEqual(expect.arrayContaining([
      { kind: 'pipe', id: 'p' }, { kind: 'valve', id: 'v' }, { kind: 'entry', id: 'a' }, { kind: 'regulator', id: 'r' },
      { kind: 'machine', id: 'm', station_id: 's1' }, { kind: 'machine', id: 'm', station_id: 's2' },
    ]));
    expect(new Set(options.map(item => item.value)).size).toBe(8);
    expect(readOutages([{ kind: 'machine', id: 'm' }])).toBeUndefined();
    const advanced = { kind: 'pipe', id: 'p', other: 'configuration importée' };
    expect(readOutages([advanced])?.[0]?.outage).toBe(advanced);
  });

  it('applique le couple nœud et pression et conserve l’exception de la démonstration GasLib-11', () => {
    const demo = { nomination_id: 'nomination_jour' };
    expect(nominationIssue(demo, ['nomination_jour'], ['nomination_jour'], ['entry01'])).toBe('');
    expect(nominationIssue(demo, undefined, ['nomination_jour'], ['entry01'])).toMatch(/pression/);
    expect(nominationIssue({ ...demo, verification_pressure_node: 'entry01' }, ['nomination_jour'], ['nomination_jour'], ['entry01']))
      .toMatch(/pression/);
    const inline = { boundaries: { a: {} }, verification_pressure_node: 'b', verification_initial_pressure_pa_abs: 6e6 };
    expect(isInlineNomination(inline)).toBe(true);
    expect(nominationIssue(inline, undefined, [], ['a', 'b'])).toMatch(/frontières/);
    expect(nominationIssue({ ...inline, nomination_id: 'a' }, undefined, ['a'], ['a', 'b'])).toMatch(/une seule source/);
  });

  it('refuse les budgets et nombres qui seraient tronqués par le navigateur ou l’API', () => {
    expect(validSearch('max_starts', 0x1_0000_0000)).toBe(false);
    expect(validSearch('max_configurations', 1.5)).toBe(false);
    expect(validSearch('seed', 0)).toBe(true);
    expect(validSearch('mass_tolerance_kg_s', 1e-6)).toBe(true);
    expect(representable({ search: { seed: JSON.parse('18446744073709551615') } })).toBe(false);
    expect(representable({ first: { conditions: [1, Infinity] } })).toBe(false);
  });
});
