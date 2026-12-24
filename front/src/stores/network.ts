import { defineStore } from 'pinia';
import { ref } from 'vue';
import type { NetworkPipeDto } from 'src/services/apiTypes';

/** Nœud tel que la carte et le schéma l'affichent. */
export interface NodeDto {
  id: string;
  x: number;
  y: number;
  lon: number | null;
  lat: number | null;
  height_m: number;
  pressure_fixed_bar: number | null;
  flow_min_m3s: number | null;
  flow_max_m3s: number | null;
}

export type PipeDto = NetworkPipeDto;

/**
 * Réseau affiché par la carte (`CesiumViewer`) et le schéma (`SchematicView`).
 *
 * Simple conteneur d'état : `StudyMapV2Page` le remplit à partir du document
 * réseau lu par l'API v2. Aucun appel réseau ici.
 */
export const useNetworkStore = defineStore('network', () => {
  const nodes = ref<NodeDto[]>([]);
  const pipes = ref<PipeDto[]>([]);
  const activeNetwork = ref<string | null>(null);

  return {
    nodes,
    pipes,
    activeNetwork,
  };
});
