import { defineStore } from 'pinia';
import { computed, ref } from 'vue';
import type { SimulationResult } from 'src/services/apiTypes';

/**
 * Résultat affiché par la carte et le schéma.
 *
 * `StudyMapV2Page` y dépose le résultat permanent v2 de la révision affichée.
 * Les vues NoVa (glissements, marges, diagnostics, verdict) et l'état des
 * équipements sont lus dans ce résultat quand il les porte.
 */
export const useSimulateStore = defineStore('simulate', () => {
  const result = ref<SimulationResult | null>(null);

  const equipmentStates = computed(() => result.value?.equipment_states ?? []);
  const pressureSlips = computed(() => result.value?.pressure_slips ?? []);
  const pressureMargins = computed(() => result.value?.pressure_margins ?? []);
  const sinkDiagnostics = computed(() => result.value?.sink_diagnostics ?? []);
  const novaVerdict = computed(() => result.value?.nova_verdict ?? null);

  /** NoVa actif si le résultat porte un verdict ou des glissements de pression. */
  const novaActive = computed(
    () => novaVerdict.value !== null || pressureSlips.value.length > 0,
  );

  return {
    result,
    equipmentStates,
    pressureSlips,
    pressureMargins,
    sinkDiagnostics,
    novaVerdict,
    novaActive,
  };
});
