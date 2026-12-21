<template>
  <section class="review" aria-label="Bilan de la nomination">
    <template v-if="outcome.verdict === 'feasible'">
      <div class="topline">
        <h3>Points nominés <span>· {{ points.length }}</span></h3>
        <q-btn dense no-caps flat icon="download" color="cyan-3" label="Tous les points en CSV"
          :disable="!points.length" @click="save" />
      </div>
      <p v-if="closest?.nominated" class="focus-point">
        <q-icon name="adjust" aria-hidden="true" />
        <span><b>{{ closest.node }}</b> · Marge de pression la plus faible de la nomination
          <strong>{{ bar(closest.nominated.margin) }} bar</strong>
          sur la borne {{ closest.nominated.bound === 'min' ? 'basse' : 'haute' }}.</span>
      </p>
      <p class="explain">
        {{ covered }} sur {{ points.length }} points avec limite de pression nominée.
        Débits positifs en injection, négatifs en soutirage. La marge affichée est celle de la borne la plus proche.
      </p>
      <q-input v-if="points.length > 8" v-model="query" dark dense outlined clearable
        class="search" label="Rechercher un point" />
      <div class="scroll-table" tabindex="0" role="region" aria-label="Pressions et débits par point">
        <table>
          <thead><tr>
            <th scope="col">Point</th>
            <th scope="col">Nominé<small>kg/s</small></th>
            <th scope="col">Calculé<small>kg/s</small></th>
            <th scope="col">Pression<small>bar abs</small></th>
            <th scope="col">Marge nomination<small>bar</small></th>
            <th scope="col">Marge réseau<small>bar</small></th>
          </tr></thead>
          <tbody>
            <tr v-for="row in filtered" :key="row.node">
              <th scope="row">{{ row.node }}</th>
              <td data-label="Nominé (kg/s)">{{ flowRange(row) }}</td>
              <td data-label="Calculé (kg/s)">{{ flow(row.delivered) }}</td>
              <td data-label="Pression (bar abs)">{{ bar(row.pressure) }}</td>
              <td v-for="key in columns" :key="key" :data-label="key === 'nominated' ? 'Marge nomination (bar)' : 'Marge réseau (bar)'">
                <template v-if="row[key]">
                  <b :class="{ 'text-amber-3': row[key].margin < 0 }">{{ bar(row[key].margin) }}</b>
                  <small>{{ row[key].bound === 'min' ? 'Basse' : 'Haute' }}
                    <template v-if="row[key].margin < 0 && row[key].tolerance_si != null"> · tol. {{ bar(row[key].tolerance_si) }} bar</template>
                  </small>
                </template>
                <span v-else class="muted">Non fournie</span>
              </td>
            </tr>
          </tbody>
        </table>
        <p v-if="!filtered.length">Aucun point à afficher.</p>
      </div>
      <p v-if="outcome.fuel" class="explain">
        Combustible des stations · {{ flow(outcome.fuel.station_fuel_kg_s) }} kg/s.
        {{ outcome.fuel.allowance === 'anchor_covers_fuel'
          ? 'L’entrée de référence peut couvrir le combustible.' : 'Débits nominés maintenus.' }}
      </p>
    </template>
    <template v-else-if="outcome.verdict === 'infeasible'">
      <h3>{{ outcome.proof_kind === 'disconnected_exit' ? 'Sortie isolée' : 'Bilan de masse incompatible' }}</h3>
      <p>{{ explainProof(outcome) }}</p>
      <details class="proof">
        <summary>Justification du moteur</summary>
        <p>{{ outcome.reason }}</p>
      </details>
      <p v-if="outcome.objects.length">Points ou ouvrages concernés · {{ outcome.objects.join(', ') }}</p>
    </template>
    <template v-else-if="outcome.violations?.length">
      <h3>Écarts sur le candidat écarté</h3>
      <p class="explain">Ces écarts orientent la recherche. Ils ne prouvent pas que la livraison est impossible.</p>
      <ul><li v-for="(v, i) of outcome.violations" :key="i">
        {{ v.object }} · {{ quantities[v.quantity] ?? v.quantity }} · borne {{ v.bound === 'min' ? 'basse' : 'haute' }} ·
        {{ v.unit === 'Pa' ? bar(v.margin) + ' bar' : flow(v.margin) + ' ' + v.unit }}
      </li></ul>
    </template>
  </section>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import type { NovaResponse } from 'src/services/apiV2';
import { bar, flow, flowRange, pointCsv, reviewPoints, explainProof } from 'src/utils/nominationReview';
import { downloadBlob } from 'src/utils/downloadBlob';

const props = defineProps<{ result: NovaResponse }>();
const outcome = computed(() => props.result.outcome);
const columns = ['nominated', 'network'] as const;
const quantities: Record<string, string> = {
  nominated_pressure: 'pression de la nomination', node_pressure: 'pression du réseau',
  nominated_injection: 'débit nominé', node_injection: 'débit du réseau',
};
const points = computed(() => outcome.value.verdict === 'feasible' ? reviewPoints(outcome.value) : []);
const closest = computed(() => points.value[0]);
const covered = computed(() => points.value.filter(row => row.nominated).length);
const query = ref('');
const filtered = computed(() => {
  const search = query.value?.trim().toLowerCase();
  return search ? points.value.filter(row => row.node.toLowerCase().includes(search)) : points.value;
});
function save() {
  downloadBlob(new Blob([pointCsv(props.result, points.value)], { type: 'text/csv;charset=utf-8' }),
    'points-' + props.result.run_id + '.csv');
}
</script>

<style scoped>
.proof { overflow-wrap: anywhere; margin-bottom: 10px; }
.proof summary { color: #83d8ea; cursor: pointer; }
.review { margin-top: 20px; font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
.topline { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; }
h3 { font-size: 17px; line-height: 1.4; font-weight: 500; letter-spacing: 0; margin: 0; }
.explain, .muted, small, h3 span { color: #b6ccde; font-size: 13px; }
.explain { margin: 8px 0; }
.focus-point { display: flex; align-items: center; gap: 10px; margin: 10px 0; padding: 11px 14px; background: #103339; border-radius: 6px; }
.focus-point strong, .focus-point i { color: #75e3cf; }
.search { max-width: 22rem; margin-bottom: 12px; }
.scroll-table { max-height: 460px; overflow: auto; border: 1px solid var(--gf-rule); border-radius: 8px; }
table { width: 100%; border-collapse: separate; border-spacing: 0; white-space: nowrap; }
td, th { text-align: right; padding: 9px 14px; border-bottom: 1px solid var(--gf-rule); }
th { font-weight: 500; }
thead th { background: #0e1e2d; position: sticky; top: 0; color: #bdd2e5; z-index: 1; }
th:first-child { position: sticky; left: 0; text-align: left; max-width: 14rem; white-space: normal; }
thead th:first-child { z-index: 2; }
tbody th { background: #152939; }
tbody tr:hover { background: #1b344a; }
tbody tr:last-child > * { border-bottom: 0; }
small { display: block; font-size: 12px; font-weight: 400; }
@media (max-width: 720px) {
  .scroll-table { max-height: 62vh; }
  table, tbody, tr { display: block; white-space: normal; }
  thead { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  tbody th:first-child { display: block; max-width: none; position: static; color: #8fe6d6; }
  td { display: grid; grid-template-columns: 1fr auto; gap: 0 6px; padding: 6px 12px; border-bottom: 0; }
  td::before { content: attr(data-label); text-align: left; font-size: 13px; color: #b6ccde; }
  td small { grid-column: 2; }
}
</style>
