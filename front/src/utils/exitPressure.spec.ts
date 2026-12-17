import { describe, expect, it } from 'vitest';
import type { NetworkDocument } from 'src/services/apiV2';
import { exitPressure } from './exitPressure';

const source: NetworkDocument = {
  network_id: 'test', network_sha256: 'a'.repeat(64), network: { edges: [], nodes: [
    { id: 'a', elevation_m: 0, kind: 'entry', pressure_bounds_pa_abs: { min: 50e5 } },
    { id: 'x', elevation_m: 0, kind: 'exit', pressure_bounds_pa_abs: { min: 30e5 } },
    { id: 'y', elevation_m: 0, kind: 'exit', pressure_bounds_pa_abs: { max: 40e5 } },
    { id: 'z', elevation_m: 0, kind: 'exit' },
  ] },
};
describe('marges de pression aux sorties du réseau', () => {
  it('ne confronte jamais deux révisions différentes', () => {
    expect(exitPressure(source, 'b'.repeat(64), { x: 27e5 })).toBeUndefined();
  });
  it('conserve le signe, le type de borne et la couverture réelle', () => {
    expect(exitPressure(source, source.network_sha256, { a: 1, x: 29e5, y: 42e5, z: 1 }))
      .toMatchObject({ total: 3, observed: 2, smallest: { node: 'y', side: 'max', marginPa: -2e5 } });
    expect(exitPressure(source, source.network_sha256, { x: 31e5, y: NaN }))
      .toMatchObject({ observed: 1, smallest: { node: 'x', side: 'min', marginPa: 1e5 } });
    expect(exitPressure(source, source.network_sha256, {})?.smallest).toBeUndefined();
  });
});
