<template>
  <section class="q-pa-md" data-testid="tube-study" aria-label="Onde de détente en tube isolé">
    <p>Après une coupure instantanée de pleine section, quel capteur voit la pression baisser en premier ?</p>
    <p class="text-amber-3 text-caption">Banc théorique autonome. Azote parfait au repos, deux fonds fermés, sans frottement ni chaleur.
      Aucun lien avec le réseau du formulaire ou sa fiche d’exercice. Aucune consigne de sécurité.</p>
    <q-form @submit="run">
      <div class="inputs">
        <q-input v-for="[key, label, unit] in tubeFields" :key="key" v-model.number="draft[key]"
          :label="label" :suffix="unit" type="number" step="any" :data-testid="'tube-' + key"
          dark outlined dense :disable="busy || !canEditStudies" />
      </div>
      <q-input v-model="draft.positions" label="Positions des capteurs depuis la gauche" suffix="m"
        data-testid="tube-positions" dark outlined dense class="q-mt-sm" :disable="busy || !canEditStudies" />
      <p class="text-caption text-grey-4 q-mt-sm">Un à huit capteurs séparés par un point-virgule. Les fonds sont inclus, la coupure est exclue.</p>
      <div class="row q-gutter-sm">
        <q-btn type="submit" color="primary" icon="play_arrow" label="Calculer la détente" no-caps
          :loading="busy" :disable="busy || !canEditStudies" />
        <q-btn type="button" flat label="Charger les capteurs SINTEF" no-caps :disable="busy || !canEditStudies" @click="draft = measuredTube()" />
        <q-btn type="button" flat label="Recharger l’exemple azote" no-caps :disable="busy || !canEditStudies" @click="draft = nitrogenTube()" />
      </div>
      <p class="text-caption text-grey-4 q-mt-sm">Essai SINTEF 11 · les baisses mesurées sont disponibles pour quatre capteurs du demi-tube droit.
        Charger ces positions puis calculer sans modifier les paramètres.</p>
    </q-form>
    <q-banner v-if="error" role="alert" class="bg-red-10 text-red-1 q-mt-md">{{ error }}</q-banner>
    <section v-if="report && chart && sample" data-testid="tube-report" class="q-mt-lg">
      <h2 tabindex="-1" ref="heading" class="text-h6 q-my-none">Premier retour à la coupure · {{ ms(report.result.horizon_s) }}</h2>
      <p class="text-caption text-grey-4">Les deux moitiés se vident séparément. La série s’arrête dès que le premier écho revient à l’ouverture.
        Les temps indiquent le passage théorique des fronts, sans délai des instruments.</p>
      <p class="text-caption text-amber-3">Sur l’essai d’azote n° 11, l’erreur absolue moyenne du modèle idéal atteint
        10,13 bar sur les 189 baisses comparées après le retour théorique au capteur. Ce calcul illustre la propagation.</p>
      <div class="metrics">
        <div>Vitesse initiale du front<strong>{{ fmt(report.result.sound_speed_m_s) }} m/s</strong></div>
        <div>Pression à la coupure<strong>{{ bar(report.result.lip_pressure_pa_abs) }}</strong></div>
        <div>Débit sortant de chaque côté<strong>{{ fmt(report.result.mass_flow_per_lip_kg_s) }} kg/s</strong></div>
      </div>
      <figure class="q-ma-none q-mt-md">
        <figcaption class="row justify-between"><strong>Pressions aux capteurs</strong><span>Départ {{ bar(report.request.pressure_pa_abs) }}</span></figcaption>
        <svg viewBox="0 0 640 168" preserveAspectRatio="none" aria-hidden="true">
          <path d="M0 44H640 M0 84H640 M0 124H640" stroke="#394a55" />
          <polyline v-for="c in chart" :key="c.id" fill="none" :points="c.points"
            :stroke="c.color" stroke-width="2.4" vector-effect="non-scaling-stroke" :stroke-dasharray="c.dash" />
          <line :x1="index * 640 / 120" :x2="index * 640 / 120" y1="0" y2="168" stroke="#fff" />
        </svg>
        <div class="row justify-between text-caption"><span>0 ms</span><span>{{ ms(report.result.horizon_s) }}</span></div>
        <div class="text-caption text-grey-4">Axe vertical de 0 à {{ bar(report.request.pressure_pa_abs) }}.
          Deux capteurs symétriques peuvent donner des courbes superposées.</div>
      </figure>
      <label class="block q-mt-md"><strong>Lecture à {{ ms(sample.time_s) }}</strong>
        <span class="q-ml-sm">Masse sortie des deux côtés · {{ fmt(sample.discharged_mass_kg) }} kg sur {{ fmt(report.result.initial_mass_kg) }} kg</span>
        <input v-model.number="index" :aria-valuetext="ms(sample.time_s)" type="range" min="0" max="120" step="1"
          class="full-width" aria-label="Instant sur le tube" />
      </label>
      <p v-if="observations" class="text-caption q-mt-sm" data-testid="tube-comparison">
        Essai 11 · baisses depuis la pression initiale de chaque série, en bar.
        <span v-if="index < observations.first_index">Déplacer le curseur à partir de {{ ms(report.result.samples[observations.first_index].time_s) }}.</span>
        Les courbes montrent le calcul idéal. La ligne « Acier » reprend un essai numérique précalculé
        avec azote réel, frottement et échange thermique. Son erreur moyenne après réflexion vaut
        0,46 bar sur les mêmes 189 points. Ce modèle est réservé à cet essai.
      </p>
      <div class="sensors">
        <div v-for="(c,j) in chart" :key="c.id" class="reading" data-testid="tube-sensor">
          <strong :style="{color:c.color}">{{ c.id }} · {{ fmt(c.position_m) }} m</strong>
          <div>{{ bar(sample.pressures_pa_abs[j]) }}</div>
          <div v-if="observations && index >= observations.first_index" class="text-caption comparison">
            <div>Baisse idéale · {{ fmt((report.request.pressure_pa_abs - sample.pressures_pa_abs[j]) / 1e5) }} bar</div>
            <div>Acier · {{ fmt(observations.taps[j].steel_drops_bar[index - observations.first_index]) }} bar</div>
            <div>{{ observations.taps[j].name }} mesurée · {{ fmt(observations.taps[j].drops_bar[index - observations.first_index]) }} bar</div>
          </div>
          <div class="text-caption">{{ phase(c, sample.time_s) }}</div>
          <div class="text-caption text-grey-4">Arrivée · {{ eventTime(c.arrival_s) }}</div>
          <div class="text-caption text-grey-4">Écho · {{ eventTime(c.reflection_s) }}</div>
        </div>
      </div>
      <p v-if="observations" class="text-caption text-grey-4 q-mt-sm">Munkejord et al., SINTEF, 2020 ·
        <a :href="'https://doi.org/' + observations.doi" class="text-cyan-3" target="_blank" rel="noopener noreferrer">Données de l’essai 11</a>
        sous <a class="text-cyan-3" href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noopener noreferrer">CC BY 4.0</a>.
        Médianes à ±100 µs, référence locale entre −45 et −5 ms.</p>
      <p class="text-caption text-grey-4 q-mt-sm">Hors fenêtre signifie que le front n’atteint pas le capteur avant l’arrêt du calcul.
        Les valeurs suivent une solution idéale, sans intervention de vanne ni changement de phase.</p>
      <div class="row q-gutter-sm">
        <q-btn flat no-caps color="cyan-3" icon="download" label="Entrée du tube" @click="save(true)" />
        <q-btn flat no-caps color="cyan-3" icon="download" label="Rapport du tube" @click="save(false)" />
      </div>
      <code class="block text-caption q-mt-xs">gazflow-back tube tube.json</code>
    </section>
  </section>
</template>

<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, shallowRef, watch } from 'vue';
import { canEditStudies, identity } from 'src/services/access';
import { apiV2, type TubeReport, type TubeStudy } from 'src/services/apiV2';
import { observationsFor, measuredTube, nitrogenTube, checkTube, prepareTube, tubeFields } from 'src/utils/tubeStudy';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';

const draft = ref(nitrogenTube());
const report = shallowRef<{request: TubeStudy; result: TubeReport}>();
const active = shallowRef<AbortController>();
const busy = computed(() => Boolean(active.value));
const error = ref('');
const heading = ref<HTMLElement>();
const index = ref(90);
const observations = computed(() => report.value && observationsFor(report.value.request));
const sample = computed(() => report.value?.result.samples[index.value]);
const fmt = new Intl.NumberFormat('fr-FR', {maximumSignificantDigits: 6}).format;
const bar = (p: number) => fmt(p / 1e5) + ' bar abs';
const ms = (t: number) => fmt(t * 1000) + ' ms';
const eventTime = (t: number) => t > (report.value?.result.horizon_s ?? 0) ? 'Hors fenêtre' : ms(t);
function phase(c: TubeReport['sensors'][number], t: number) {
  if (t < c.arrival_s) return 'Avant le front';
  return t < c.reflection_s ? 'Détente directe' : 'Après réflexion';
}
const colors = ['#67e8f9','#ffcb7c','#b4fbc9','#ffa6cc','#d0baff','#fb9a83','#f2ef80','#acccff'];
const chart = computed(() => {
  if (!report.value) return;
  const {request: q, result: r} = report.value;
  return r.sensors.map((s, j) => ({
    ...s, id: 'C' + (j + 1), color: colors[j], dash: j % 2 ? '6 4' : 'none',
    points: r.samples.map((a, i) => [i * 640 / 120, 4 + 160 * (1 - a.pressures_pa_abs[j] / q.pressure_pa_abs)].join(',')).join(' '),
  }));
});

function clear() {
  active.value?.abort();
  active.value = undefined;
  report.value = undefined;
  error.value = '';
  index.value = 90;
}
watch(draft, clear, {deep:true, flush:'sync'});
watch(identity, () => { draft.value = nitrogenTube(); }, {flush:'sync'});
onUnmounted(clear);

async function run() {
  if (!canEditStudies.value || busy.value) return;
  clear();
  const controller = new AbortController();
  active.value = controller;
  try {
    const request = prepareTube(draft.value);
    const result = await apiV2.simulateTube(request, controller.signal);
    if (controller.signal.aborted) return;
    checkTube(result, request);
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
  const data = input ? report.value.request : {schema_version:'gazflow-tube-report/v1', ...report.value, observations:observations.value};
  downloadBlob(new Blob([JSON.stringify(data, null, 2)], {type:'application/json'}), input ? 'tube.json' : 'rapport-tube.json');
}
</script>

<style scoped>
h2 { scroll-margin-top: 76px; }
.inputs, .metrics, .sensors { display:grid; gap:10px; }
.inputs { grid-template-columns: repeat(auto-fit, minmax(min(100%, 238px), 1fr)); }
.metrics { grid-template-columns: repeat(auto-fit, minmax(min(100%, 205px), 1fr)); }
.sensors { grid-template-columns: repeat(auto-fit, minmax(min(100%, 190px), 1fr)); }
.metrics div, .reading { border:1px solid #435866; border-radius:8px; padding:10px; background:#14222c; overflow-wrap:anywhere; }
.comparison { color:#bfe1fa; border-block:1px solid #435866; margin:4px 0; padding:4px 0; }
.metrics strong { display:block; font-size:1.12rem; }
svg { display:block; width:100%; height:168px; background:#111c24; margin:6px 0; }
code, section { overflow-wrap:anywhere; }
</style>
