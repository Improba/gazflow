import { describe, expect, it } from 'vitest';
import type { CharacteristicPipeRun, CharacteristicPipeStep } from 'src/services/apiV2';
import { exampleCharacteristicPipe, prepareCharacteristicPipe, summarizeCharacteristicPipe } from './characteristicPipeStudy';

const sample = (t: number, outlet_pa: number, mass = 15_079): CharacteristicPipeStep => ({
  t, outlet_pa, inlet_pa: 2_999_000, mass,
  flow: 0, inlet_kg: 0, outlet_kg: 0, defect_kg: 0, local_defect_kg: 0,
});

const result = (samples: CharacteristicPipeStep[], action_s: number | null): CharacteristicPipeRun => ({
  method: 'isolated_characteristic_pipe/v1', initial_mass_kg: 15_079.6447,
  action_s, profiles: [], samples, invariant_range_pa: [-1000, 0],
});

describe('Saisie de la conduite isolée', () => {
  it('reprend la géométrie, le profil amont et le calendrier du témoin R03', () => {
    expect(prepareCharacteristicPipe(exampleCharacteristicPipe())).toEqual({
      minimumPa: 2_999_800,
      request: {
        pipe: {
          length_m: 1600, diameter_m: 0.8, roughness_m: 0.00001,
          p0_pa: 3_000_000, temperature_k: 320, specific_gas_constant_j_kg_k: 500,
          source_pa: [[0, 3_000_000], [2, 2_999_937.5], [4, 2_999_750], [6, 2_999_437.5], [8, 2_999_000]],
        },
        cells: 64, duration_s: 8, max_step_s: 0.125, friction: true,
        closure: { kind: 'below', outlet_pa: 2_999_754.8828125 }, profile_times_s: [4, 8],
      },
    });
  });

  it.each([[64, 0.125], [128, 0.0625], [256, 0.03125]])('prépare les deux seuils sur %i mailles', (cells, step) => {
    for (const [closurePressure, outlet_pa] of [[29.997548828125, 2_999_754.8828125], [29.9925, 2_999_250]]) {
      const { request, minimumPa } = prepareCharacteristicPipe({ ...exampleCharacteristicPipe(), cells, step, closurePressure });
      expect(request).toMatchObject({ cells, max_step_s: step, closure: { kind: 'below', outlet_pa } });
      expect(request).not.toHaveProperty('minimum_outlet_pa_abs');
      expect(minimumPa).toBe(2_999_800);
    }
  });

  it('autorise un profil qui s’arrête à la fermeture programmée et un profil de sortie vide', () => {
    const draft = exampleCharacteristicPipe();
    draft.source.splice(2);
    const prepared = prepareCharacteristicPipe({ ...draft, closure: 'at', closureTime: 4, profiles: '' });
    expect(prepared.request.closure).toEqual({ kind: 'at', time_s: 4 });
    expect(prepared.request.profile_times_s).toEqual([]);
    expect(() => prepareCharacteristicPipe({ ...draft, closure: 'never' })).toThrow('profil de pression');
  });

  it('refuse une saisie hors domaine ou budget avant le POST', () => {
    const draft = exampleCharacteristicPipe();
    expect(() => prepareCharacteristicPipe({ ...draft, cells: 4097 })).toThrow('4 096');
    expect(() => prepareCharacteristicPipe({ ...draft, step: 0.0001 })).toThrow('budget');
    expect(() => prepareCharacteristicPipe({ ...draft, closurePressure: 30 })).toThrow('inférieur');
    expect(() => prepareCharacteristicPipe({ ...draft, profiles: '4 8 8' })).toThrow('croissants');
    expect(() => prepareCharacteristicPipe({ ...draft, minimumPressure: '' })).toThrow('limite basse');
    expect(() => prepareCharacteristicPipe({ ...draft, source: [...draft.source].reverse() })).toThrow('croissants');
  });
});

describe('Restitution de la conduite isolée', () => {
  it('conserve le refus de pression alors que le seuil de fermeture reste inatteint', () => {
    const { request, minimumPa } = prepareCharacteristicPipe({ ...exampleCharacteristicPipe(), closurePressure: 29.9925 });
    const outcome = summarizeCharacteristicPipe(result([sample(4, 2_999_990), sample(8, 2_999_500, 15_078)], null), request, minimumPa);
    expect(outcome).toMatchObject({ minimum: { timeS: 8, pressurePa: 2_999_500 }, marginPa: -300, actionS: null, final: { mass: 15_078 } });
  });

  it('restitue l’action au premier échantillon strictement sous le seuil', () => {
    const { request, minimumPa } = prepareCharacteristicPipe(exampleCharacteristicPipe());
    const samples = [sample(6.625, 2_999_754.8828125), sample(6.75, 2_999_700), sample(8, 2_999_500)];
    expect(summarizeCharacteristicPipe(result(samples, 6.75), request, minimumPa).actionS).toBe(6.75);
    expect(() => summarizeCharacteristicPipe(result(samples, 6.625), request, minimumPa)).toThrow('action');
  });

  it('inclut la pression initiale dans le minimum et refuse une série incomplète', () => {
    const { request, minimumPa } = prepareCharacteristicPipe({ ...exampleCharacteristicPipe(), closure: 'never' });
    const present = summarizeCharacteristicPipe(result([sample(8, 3_000_100)], null), request, minimumPa);
    expect(present.minimum).toEqual({ timeS: 0, pressurePa: 3_000_000 });
    expect(() => summarizeCharacteristicPipe(result([sample(7, 3_000_100)], null), request, minimumPa)).toThrow('incomplet');
  });

  it('distingue la limite aval du seuil de fermeture, y compris au départ', () => {
    const { request } = prepareCharacteristicPipe({ ...exampleCharacteristicPipe(), closure: 'never' });
    const run = result([sample(4, 2_999_800), sample(6, 2_999_700), sample(8, 2_999_900)], null);
    expect(summarizeCharacteristicPipe(run, request, 2_999_800).firstBelowS).toBe(6);
    expect(summarizeCharacteristicPipe(run, request, 2_999_700).firstBelowS).toBeNull();
    expect(summarizeCharacteristicPipe(run, request, 3_000_001).firstBelowS).toBe(0);
  });
});
