<template>
  <section class="q-pa-md" data-testid="vessel-study" aria-label="Décharge de cuve">
    <p>Comment l’échange thermique avec la paroi influe-t-il sur le temps nécessaire pour atteindre la pression cible ?</p>
    <p class="text-amber-3 text-caption">Cuve seule, gaz parfait monophasique, section et contre-pression constantes.
      Les hypothèses thermiques ne bornent pas toutes les situations réelles. Aucune rupture de conduite ni consigne de sécurité.</p>
    <q-form @submit="run">
      <div class="inputs">
        <q-input v-for="[key, label, unit] in vesselFields" :key="key" v-model.number="draft[key]"
          :label="label" :suffix="unit" type="number" step="any" :data-testid="'vessel-' + key"
          dark outlined dense :disable="busy || !canEditStudies" />
      </div>
      <p class="text-caption text-grey-4 q-mt-sm">Utiliser le diamètre équivalent à la section de passage effective, pertes déjà comprises.
        L’exemple décrit de l’air, avec une ouverture instantanée.</p>
      <q-toggle v-model="draft.finiteExchange" label="Ajouter l’échange thermique fini" dark
        data-testid="vessel-finite-exchange" :disable="busy || !canEditStudies" />
      <div v-if="draft.finiteExchange" class="q-mb-sm">
        <div class="conductance">
          <q-input v-model.number="draft.wallConductance" label="Conductance thermique UA" suffix="W/K"
            type="number" step="any" data-testid="vessel-wall-conductance" aria-describedby="vessel-exchange-help"
            dark outlined dense :disable="busy || !canEditStudies" />
        </div>
        <p id="vessel-exchange-help" class="text-caption text-grey-4 q-mt-sm q-mb-none">
          La paroi reste à la température initiale du gaz T₀. À UA constant, la puissance thermique reçue par le gaz à la température T vaut UA × (T₀ − T).
        </p>
      </div>
      <div class="row q-gutter-sm">
        <q-btn type="submit" color="primary" icon="play_arrow" label="Comparer les décharges" no-caps
          :loading="busy" :disable="busy || !canEditStudies" />
        <q-btn type="button" flat label="Recharger l’exemple air" no-caps :disable="busy || !canEditStudies" @click="draft = airVessel()" />
      </div>
    </q-form>
    <q-banner v-if="error" role="alert" class="bg-red-10 text-red-1 q-mt-md">{{ error }}</q-banner>
    <section v-if="report && chart" aria-live="polite" class="q-mt-lg" data-testid="vessel-report">
      <h2 tabindex="-1" ref="heading" class="text-h6 q-my-none">Temps pour atteindre {{ bar(report.request.target_pa_abs) }}</h2>
      <div class="cards q-my-sm">
        <div v-for="c in chart.curves" :key="c.name" class="hypothesis">
          <strong :style="{color: c.color}">{{ c.name }}</strong>
          <div class="text-h5">{{ c.series.target_s === null ? 'Cible non atteinte' : seconds(c.series.target_s, c.finite) }}</div>
          <div class="text-caption">Fin du régime sonique · {{ seconds(c.series.sonic_end_s, c.finite) }}</div>
          <div v-if="c.finite" class="text-caption">Équilibre asymptotique avec la contre-pression</div>
          <div v-else class="text-caption">Équilibre · {{ seconds(c.series.equalization_s) }}</div>
          <div v-if="c.finite && report.request.wall_conductance_w_k !== undefined" class="text-caption">
            UA = {{ fmt(report.request.wall_conductance_w_k) }} W/K
          </div>
        </div>
      </div>
      <p class="text-caption text-grey-4">Durée étudiée · {{ seconds(report.request.duration_s) }}.
        Si l’écoulement est subsonique dès le départ, il n’y a aucune transition sonique.</p>
      <p class="text-caption q-my-sm" v-if="chart.both">Écart entre les temps de passage adiabatique et isotherme · <strong>{{ seconds(chart.difference) }}</strong></p>
      <figure class="q-ma-none">
        <figcaption class="row justify-between"><strong>Pression de la cuve</strong><span>Départ {{ bar(report.request.pressure_pa_abs) }}</span></figcaption>
        <svg viewBox="0 0 640 164" preserveAspectRatio="none" aria-hidden="true">
          <path d="M0 42H640 M0 82H640 M0 122H640" stroke="#394a55" />
          <line x1="0" x2="640" :y1="chart.target" :y2="chart.target" stroke="#edeff3" stroke-dasharray="4 4" />
          <polyline v-for="c in chart.curves" :key="c.name" fill="none" :points="c.points"
            :stroke="c.color" stroke-width="2.6" vector-effect="non-scaling-stroke" :stroke-dasharray="c.dash" />
          <template v-for="c in chart.curves" :key="c.name">
            <line v-if="c.series.target_s !== null" :x1="640 * (c.series.target_s / report.request.duration_s)"
              :x2="640 * (c.series.target_s / report.request.duration_s)" :y1="chart.target - 7" :y2="chart.target + 7"
              :stroke="c.color" stroke-width="3" vector-effect="non-scaling-stroke" />
          </template>
          <line :x1="index * 640 / 120" :x2="index * 640 / 120" y1="0" y2="164" stroke="#fff" />
        </svg>
        <div class="row justify-between text-caption"><span>0 s</span><span>Contre-pression {{ bar(report.request.back_pressure_pa_abs) }}</span><span>{{ seconds(report.request.duration_s) }}</span></div>
        <div class="text-caption">Trait continu pour la cuve adiabatique, tirets pour la cuve isotherme<span v-if="report.result.finite_exchange">, alternance de tirets et de points pour l’échange fini</span>, pointillés blancs pour la cible.</div>
      </figure>
      <label class="block q-mt-md">Lire à {{ seconds(report.result.adiabatic.samples[index].time_s) }}
        <input v-model.number="index" :aria-valuetext="seconds(report.result.adiabatic.samples[index].time_s)" type="range" min="0" max="120" step="1" class="full-width" aria-label="Instant de lecture" />
      </label>
      <div class="cards">
        <dl v-for="c in chart.curves" :key="c.name" class="q-my-sm">
          <dt class="text-weight-bold" :style="{color:c.color}">{{ c.name }}</dt>
          <dd>{{ bar(c.series.samples[index].pressure_pa_abs) }} · {{ fmt(c.series.samples[index].temperature_k) }} K</dd>
          <dd>Masse sortie · {{ fmt(c.series.samples[index].discharged_mass_kg) }} kg</dd>
          <dd>Débit sortant · {{ fmt(c.series.samples[index].mass_flow_kg_s) }} kg/s</dd>
          <dd>Chaleur cumulée reçue · {{ fmt(c.series.samples[index].wall_heat_j / 1000) }} kJ</dd>
        </dl>
      </div>
      <p class="text-caption">Stock initial de {{ fmt(report.result.initial_mass_kg) }} kg.
        La chaleur reçue en isotherme est celle qu’il faudrait fournir pour maintenir la température initiale.
        <span v-if="report.result.finite_exchange"> En échange fini, le débit peut devenir nul à la précision du calcul.</span>
      </p>
      <div class="row q-gutter-sm">
        <q-btn flat no-caps color="cyan-3" icon="download" label="Entrée CLI" @click="save(true)" />
        <q-btn flat no-caps color="cyan-3" icon="download" label="Rapport de cuve" @click="save(false)" />
      </div>
      <code class="block text-caption q-mt-xs">gazflow-back vessel cuve.json</code>
    </section>
  </section>
</template>

<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, shallowRef, watch } from 'vue';
import { canEditStudies, identity } from 'src/services/access';
import { apiV2, type VesselRun, type VesselStudy } from 'src/services/apiV2';
import { airVessel, checkVessel, prepareVessel, vesselFields } from 'src/utils/vesselStudy';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';

const draft = ref(airVessel());
const report = shallowRef<{request: VesselStudy; result: VesselRun}>();
const active = shallowRef<AbortController>();
const busy = computed(() => Boolean(active.value));
const error = ref('');
const heading = ref<HTMLElement>();
const index = ref(120);
const fmt = new Intl.NumberFormat('fr-FR', {maximumSignificantDigits: 6}).format;
const fmtEstimate = new Intl.NumberFormat('fr-FR', {maximumSignificantDigits: 4}).format;
const bar = (p: number) => fmt(p / 1e5) + ' bar abs';
const seconds = (t: number | null, estimate = false) => {
  if (t === null) return 'Aucun passage';
  return estimate ? `≈ ${fmtEstimate(t)} s` : `${fmt(t)} s`;
};
const chart = computed(() => {
  if (!report.value) return null;
  const {request: r, result} = report.value;
  const y = (p: number) => 2 + 160 * ((r.pressure_pa_abs - p) / (r.pressure_pa_abs - r.back_pressure_pa_abs));
  const series = [
    { name: 'Adiabatique', color: '#67e8f9', dash: 'none', series: result.adiabatic, finite: false },
    { name: 'Isotherme', color: '#ffcb7c', dash: '9 4', series: result.isothermal, finite: false },
  ];
  if (result.finite_exchange) {
    series.push({ name: 'Échange thermique fini', color: '#c4b5fd', dash: '9 4 2 4', series: result.finite_exchange, finite: true });
  }
  const curves = series.map(c => ({...c, points: c.series.samples.map((s, i) => [i * 640 / 120, y(s.pressure_pa_abs)].join(',')).join(' ')}));
  const a = result.adiabatic.target_s;
  const b = result.isothermal.target_s;
  return {curves, target: y(r.target_pa_abs), both: a !== null && b !== null, difference: Math.abs((a ?? 0) - (b ?? 0))};
});

function clear() {
  active.value?.abort();
  active.value = undefined;
  report.value = undefined;
  error.value = '';
  index.value = 120;
}
watch(draft, clear, {deep:true, flush:'sync'});
watch(identity, () => { draft.value = airVessel(); }, {flush:'sync'});
onUnmounted(clear);

async function run() {
  if (!canEditStudies.value || busy.value) return;
  clear();
  const controller = new AbortController();
  active.value = controller;
  try {
    const request = prepareVessel(draft.value);
    const result = await apiV2.simulateVessel(request, controller.signal);
    if (controller.signal.aborted) return;
    checkVessel(result, request);
    report.value = {request, result};
    await nextTick();
    if (!controller.signal.aborted) heading.value?.focus();
  } catch (e) {
    if (!controller.signal.aborted) error.value = formatApiError(e);
  } finally {
    if (active.value === controller) active.value = undefined;
  }
}
function save(input: boolean) {
  if (!report.value || !canEditStudies.value) return;
  const data = input ? report.value.request : {schema_version:'gazflow-vessel-report/v1', ...report.value};
  downloadBlob(new Blob([JSON.stringify(data, null, 2)], {type:'application/json'}), input ? 'cuve.json' : 'rapport-cuve.json');
}
</script>

<style scoped>
h2 { scroll-margin-top: 76px; }
.inputs, .cards { display:grid; gap: 12px; }
.inputs { grid-template-columns: repeat(auto-fit, minmax(min(100%, 245px), 1fr)); }
.conductance { max-width: 290px; }
.cards { grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr)); }
.hypothesis { border:1px solid #435866; border-radius:8px; padding:12px; background:#14222c; }
svg { display:block; width:100%; height:164px; background:#111c24; margin:6px 0; }
dd { margin:2px 0; }
code, dd, .hypothesis { overflow-wrap:anywhere; }
@media (max-width:640px) { .cards { grid-template-columns:1fr; gap:6px; } }
</style>
