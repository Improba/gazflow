<template>
  <section v-if="declaration" class="q-my-sm q-pa-sm bg-blue-grey-10 text-grey-2 rounded-borders">
    <strong>Pressions minimales d’entrée · Déclaration externe</strong>
    <p class="q-mb-xs">Les minima en Pa absolus proviennent des tables. Le dossier décrit leur conversion
      sans authentifier son auteur. Vérifiez la décision sur la topologie GasLib d’origine.</p>
    <ul class="q-my-sm">
      <li v-for="row in declaration.decisions" :key="row.object">
        <strong>{{ row.object }}</strong> · {{ row.original_value }} {{ row.original_unit }}
        → {{ row.minimum_pa_abs }} Pa abs
        ({{ row.interpretation === 'zero_gauge' ? 'zéro relatif' : 'minimum absolu corrigé' }})
      </li>
    </ul>
    <details>
      <summary>Vérifier la référence atmosphérique et le fichier source</summary>
      <div>Atmosphère · {{ declaration.atmosphere_pa_abs }} Pa abs</div>
      <div class="text-break">SHA-256 du .net · <code>{{ declaration.net_sha256 }}</code></div>
    </details>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { ImportReceipt } from 'src/services/apiV2';

type Declaration = {
  review: {
    atmosphere_pa_abs: number;
    net_sha256: string;
    decisions: {
      object: string;
      original_value: string;
      original_unit: string;
      minimum_pa_abs: number;
      interpretation: 'zero_gauge' | 'corrected_absolute';
    }[];
  };
};
const props = defineProps<{ applied: ImportReceipt['applied'] }>();
const declaration = computed(() => {
  const item = props.applied.find(row => row.field === 'inlet_pressure_review' && row.source === 'external_declaration');
  return (item?.value as Declaration | undefined)?.review;
});
</script>

<style scoped>
section { overflow-wrap: anywhere; }
</style>
