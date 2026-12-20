<template>
  <section class="profile" aria-label="Profil des tronçons R23">
    <div class="profile-intro">
      <h3>{{ report.study }}</h3>
      <time :datetime="report.time_utc">{{ instant.format(new Date(report.time_utc)) }} UTC</time>
      <p>Lecture déclarative d’un scénario hors ligne de refroidissement du méthane avec de l’eau pure.</p>
    </div>

    <dl class="profile-counts" aria-label="Nombre de tronçons par état des hydrates">
      <div v-for="state in states" :key="state" :class="state">
        <dt>{{ hydrateLabels[state] }}</dt>
        <dd>{{ counts[state] }}</dd>
      </div>
    </dl>

    <div class="profile-filters">
      <label v-if="report.pipes.length > 1">
        Conduite
        <select v-model="pipeFilter" @change="page = 1">
          <option value="">Toutes les conduites</option>
          <option v-for="pipe in report.pipes" :key="pipe.id" :value="pipe.id">{{ pipe.id }}</option>
        </select>
      </label>
      <label v-if="rows.length > 1">
        État des hydrates
        <select v-model="stateFilter" @change="page = 1">
          <option value="">Tous les états</option>
          <option v-for="state in states" :key="state" :value="state">{{ hydrateLabels[state] }}</option>
        </select>
      </label>
    </div>

    <div v-if="activePipe && activePipe.segments.length > 1 && activePipe.segments.length <= 48" class="profile-axis">
      <div class="profile-axis-label">
        <span>{{ activePipe.id }} · 0 m</span>
        <span>{{ quantity(activePipe.length_m) }} m</span>
      </div>
      <div class="profile-band" aria-hidden="true">
        <span v-for="segment in activePipe.segments" :key="segment.from_m" :class="segment.hydrate"
          :style="{ flexBasis: `${(segment.to_m - segment.from_m) / activePipe.length_m * 100}%` }" />
      </div>
    </div>

    <p class="profile-position" role="status">
      <template v-if="matches.length">
        Tronçons {{ offset + 1 }} à {{ offset + visibleRows.length }} sur {{ matches.length }}.
        Distances depuis l’origine de chaque conduite.
      </template>
      <template v-else>Aucun tronçon ne correspond aux filtres.</template>
    </p>
    <ul v-if="visibleRows.length" class="profile-segments" role="list" aria-label="Tronçons affichés">
      <li v-for="{ pipeId, segment, label } in visibleRows" :key="label" :class="segment.hydrate">
        <div class="profile-segment-heading">
          <h4>{{ pipeId }} · {{ quantity(segment.from_m) }} à {{ quantity(segment.to_m) }} m</h4>
          <span class="profile-chip">{{ hydrateLabels[segment.hydrate] }}</span>
        </div>
        <dl class="profile-values">
          <div>
            <dt>Eau libre</dt>
            <dd>{{ waterLabels[segment.free_water] }}</dd>
          </div>
          <div>
            <dt>Pression</dt>
            <dd>{{ segment.pressure_pa_abs === null ? 'Indisponible' : `${quantity(segment.pressure_pa_abs)} Pa abs` }}</dd>
          </div>
          <div>
            <dt>Température</dt>
            <dd>{{ segment.temperature_k === null ? 'Indisponible' : `${quantity(segment.temperature_k)} K` }}</dd>
          </div>
        </dl>
        <p v-if="segment.reason" class="profile-reason">{{ hydrateReasonLabels[segment.reason] }}</p>
      </li>
    </ul>
    <div v-if="pageCount > 1" class="profile-pages" role="group" aria-label="Pages de tronçons">
      <q-btn flat dense no-caps label="Précédente" :disable="page === 1" @click="page--" />
      <span>Page {{ page }} sur {{ pageCount }}</span>
      <q-btn flat dense no-caps label="Suivante" :disable="page === pageCount" @click="page++" />
    </div>

    <details class="profile-source">
      <summary>Provenance déclarée</summary>
      <dl>
        <dt>Modèle</dt><dd><code>{{ report.model }}</code></dd>
        <dt>Empreinte SHA-256 des observations d’entrée</dt><dd><code>{{ report.input_sha256 }}</code></dd>
      </dl>
    </details>
  </section>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import { hydrateReasonLabels, type HydratesProfile } from 'src/utils/hydratesProfile';

const props = defineProps<{ report: HydratesProfile }>();
const hydrateLabels = {
  possible: 'Hydrates possibles',
  indeterminate: 'Hydrates indéterminés',
  above_boundary: 'Au-dessus de la frontière des hydrates',
} as const;
const waterLabels = {
  condensation_possible: 'Condensation possible',
  above_dew_point: 'Au-dessus du point de rosée',
  indeterminate: 'Indéterminée',
} as const;
const states = ['possible', 'indeterminate', 'above_boundary'] as const;
const pageSize = 12;
const page = ref(1);
const pipeFilter = ref('');
const stateFilter = ref('');
const instant = new Intl.DateTimeFormat('fr-FR', { dateStyle: 'medium', timeStyle: 'medium', timeZone: 'UTC' });
const decimal = new Intl.NumberFormat('fr-FR', { maximumSignificantDigits: 21 });
const scientific = new Intl.NumberFormat('fr-FR', { notation: 'scientific', maximumSignificantDigits: 21 });

const rows = computed(() => props.report.pipes.flatMap(pipe => pipe.segments.map(segment => ({
  pipeId: pipe.id, segment, label: `${pipe.id}:${segment.from_m}`,
}))));
const counts = computed(() => {
  const total = { possible: 0, indeterminate: 0, above_boundary: 0 };
  for (const { segment } of rows.value) total[segment.hydrate]++;
  return total;
});
const activePipe = computed(() => props.report.pipes.length === 1 ? props.report.pipes[0]
  : props.report.pipes.find(pipe => pipe.id === pipeFilter.value));
const matches = computed(() => rows.value.filter(({ pipeId, segment }) =>
  (!pipeFilter.value || pipeId === pipeFilter.value) && (!stateFilter.value || segment.hydrate === stateFilter.value)));
const pageCount = computed(() => Math.ceil(matches.value.length / pageSize));
const offset = computed(() => (page.value - 1) * pageSize);
const visibleRows = computed(() => matches.value.slice(offset.value, offset.value + pageSize));

function quantity(value: number): string {
  return (value > 0 && value < 0.001 ? scientific : decimal).format(value);
}
</script>

<style scoped>
.profile {
  --possible: #ffc783;
  --indeterminate: #d3b9f4;
  --above: var(--gf-accent, #65e2ce);
  margin: .75rem 0;
  overflow-wrap: anywhere;
}
.possible { --state-color: var(--possible); }
.indeterminate { --state-color: var(--indeterminate); }
.above_boundary { --state-color: var(--above); }
.profile-intro h3 { margin: 0 0 .2rem; font-size: 1.15rem; line-height: 1.35; }
.profile-intro time, .profile-intro p, .profile-position, .profile-axis-label, dt {
  color: var(--gf-muted, #b6c4d2);
  font-size: .85rem;
}
.profile-intro p { margin: .5rem 0 0; }
.profile-counts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 8rem), 1fr));
  gap: .5rem;
  margin: 1rem 0;
}
.profile-counts div {
  display: flex;
  flex-direction: column-reverse;
  justify-content: flex-end;
  padding: .5rem .65rem;
  background: #101e2c;
  border: 1px solid var(--gf-rule, #2b3f53);
  border-top: 2px solid var(--state-color);
  border-radius: .5rem;
}
dd { margin: 0; }
.profile-counts dd { color: var(--state-color); font-size: 1.45rem; font-weight: 650; }
.profile-filters { display: flex; flex-wrap: wrap; gap: .65rem; }
.profile-filters label { flex: 1 1 10rem; min-width: 0; font-size: .85rem; }
.profile-filters select {
  display: block;
  width: 100%;
  min-height: 2.75rem;
  margin-top: .2rem;
  padding: .3rem .5rem;
  border: 1px solid #6b8197;
  border-radius: .35rem;
  color: inherit;
  background: #101e2c;
  color-scheme: dark;
  font: inherit;
}
.profile-filters select:focus-visible { outline: 2px solid var(--above); outline-offset: 2px; }
.profile-axis { margin-top: .9rem; }
.profile-axis-label, .profile-pages {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: .3rem .75rem;
}
.profile-band {
  display: flex;
  height: .4rem;
  margin-top: .25rem;
  overflow: hidden;
  border-radius: .25rem;
}
.profile-band span { background: var(--state-color); }
.profile-position { margin: .75rem 0 .4rem; }
.profile-segments { display: grid; gap: .4rem; padding: 0; margin: 0; list-style: none; }
.profile-segments li {
  padding: .5rem .65rem;
  border: 1px solid var(--gf-rule, #2b3f53);
  border-inline-start: 2px solid var(--state-color);
  border-radius: .35rem;
}
.profile-segment-heading { display: flex; align-items: baseline; flex-wrap: wrap; gap: .2rem .65rem; }
.profile-segment-heading h4 { flex: 1 1 9rem; margin: 0; font-size: .95rem; line-height: 1.4; }
.profile-chip { color: var(--state-color); font-size: .82rem; font-weight: 600; }
.profile-values { display: flex; flex-wrap: wrap; gap: .15rem 1rem; margin: .3rem 0 0; }
.profile-values dd { font-size: .87rem; }
.profile-reason { margin: .3rem 0 0; color: var(--indeterminate); font-size: .85rem; }
.profile-pages { margin-top: .5rem; }
.profile-pages :deep(.q-btn) { min-height: 2.75rem; }
.profile-source { margin-top: .75rem; }
.profile-source summary { cursor: pointer; }
.profile-source dl { margin: .4rem 0 0; }
</style>
