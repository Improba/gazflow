import { defineStore } from 'pinia';
import { ref } from 'vue';

export type SelectionKind = 'node' | 'pipe';

/**
 * Sélection courante sur la carte (nœud ou conduite).
 *
 * La modification du réseau passe par l'éditeur de révision v2
 * (`NetworkRevisionEditor`) ; ce magasin ne garde que la sélection.
 */
export const useEditorStore = defineStore('editor', () => {
  const selectedKind = ref<SelectionKind | null>(null);
  const selectedId = ref<string | null>(null);

  function clearSelection() {
    selectedKind.value = null;
    selectedId.value = null;
  }

  function selectNode(id: string) {
    selectedKind.value = 'node';
    selectedId.value = id;
  }

  function selectPipe(id: string) {
    selectedKind.value = 'pipe';
    selectedId.value = id;
  }

  return {
    selectedKind,
    selectedId,
    clearSelection,
    selectNode,
    selectPipe,
  };
});
