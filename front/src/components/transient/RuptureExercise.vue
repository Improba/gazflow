<template>
  <q-expansion-item dark icon="route" label="Préparer un exercice de rupture"
    :caption="'Géométrie seule · ' + document.network_id + ' · hors calcul hydraulique'">
    <section class="q-pa-md" data-testid="rupture-exercise">
      <p class="text-amber-3">Fiche de formation locale. Le moteur refuse la rupture en conduite.
        Aucun débit de fuite, front de pression ou délai d’intervention n’est calculé.</p>
      <p class="text-caption">Réseau du formulaire · {{ document.network_id }} · Empreinte {{ document.network_sha256 }}.
        La fiche reste indépendante de la journée et des archives ouvertes.</p>
      <div class="row items-center q-gutter-sm">
        <q-select class="col" dark dense outlined use-input hide-selected :model-value="null" :options="options"
          :label="form.route.length ? 'Prolonger le tracé' : 'Choisir la première conduite et le sens'"
          @filter="filter" @update:model-value="add" :disable="reading || !choices.length"
          data-testid="rupture-pipe" :input-debounce="0" />
        <q-btn type="button" flat icon="undo" aria-label="Retirer la dernière conduite"
          :disable="reading || !form.route.length" @click="form.route.pop()" />
      </div>
      <p v-if="!choices.length" class="text-caption">Aucune conduite supplémentaire sur un tracé simple.</p>
      <ol v-if="path.segments.length" class="q-pl-md">
        <li v-for="s in path.segments" :key="s.pipe.id" :class="s.pipe.id === preview.point?.pipe.id ? 'text-cyan-3' : ''">
          {{ s.pipe.id }} · {{ s.origin }} → {{ s.destination }} · PK {{ fmt(s.start / 1000) }} à {{ fmt(s.end / 1000) }} km
        </li>
      </ol>
      <div class="inputs q-mt-md">
        <q-input v-model.number="form.distance_km" :disable="reading" label="Point kilométrique" suffix="km"
          data-testid="rupture-km" type="number" step="any" dark dense outlined />
        <q-input v-model.number="form.time_s" :disable="reading" label="Instant dans l’exercice" suffix="s"
          type="number" step="any" dark dense outlined />
        <q-select v-model="form.unit" :disable="reading" label="Unité du diamètre du trou" :options="units"
          emit-value map-options dark dense outlined />
        <q-input v-model.number="form.opening" :disable="reading" label="Diamètre du trou"
          :suffix="form.unit === 'mm' ? 'mm' : '%'" type="number" step="any" dark dense outlined />
        <q-input v-model.number="form.back_pressure_bar_abs" :disable="reading" label="Contre-pression de l’exercice" suffix="bar abs"
          type="number" step="any" dark dense outlined />
      </div>
      <p v-if="preview.point" class="q-mt-md" role="status" data-testid="rupture-location">
        <strong>{{ preview.point.pipe.id }}</strong> · {{ fmt(preview.point.from) }} m depuis {{ preview.point.pipe.from }}
        dans le sens de référence du réseau. Trou de {{ fmt(preview.point.diameter) }} mm pour
        {{ fmt(preview.point.pipe.diameter_m * 1000) }} mm de conduite, soit
        <strong>{{ fmt(preview.point.areaPercent) }} % de la section</strong>.
      </p>
      <p v-else class="q-mt-sm text-amber-3">{{ preview.reason }}</p>
      <div class="row q-gutter-sm">
        <q-btn no-caps color="primary" icon="download" label="Exporter la fiche" :disable="reading || !preview.point" @click="save" />
        <q-btn no-caps flat icon="upload" label="Relire une fiche" :disable="reading" @click="input?.click()" />
        <input ref="input" type="file" accept=".json" hidden @change="load" />
        <q-btn no-caps flat icon="restart_alt" label="Effacer la fiche" :disable="reading" @click="form = empty()" />
      </div>
      <p v-if="message" class="q-mt-sm text-amber-3" role="alert">{{ message }}</p>
    </section>
  </q-expansion-item>
</template>

<script setup lang="ts">
import { computed, onUnmounted, ref, watch } from 'vue';
import type { NetworkDocument } from 'src/services/apiV2';
import { identity } from 'src/services/access';
import { downloadBlob } from 'src/utils/downloadBlob';
import { decodeExercise, encodeExercise, extensions, locate, maxExerciseBytes, pipesOf, trace,
  type Exercise, type Leg } from 'src/utils/ruptureExercise';

const props = defineProps<{document: NetworkDocument}>();
const empty = (): Exercise => ({route: [], time_s: 0, distance_km: 0, opening: 10, unit: 'percent_diameter', back_pressure_bar_abs: 1.01325});
const units = [{label:'% du diamètre de la conduite',value:'percent_diameter'}, {label:'Millimètres',value:'mm'}];
const fmt = new Intl.NumberFormat('fr-FR', {maximumSignificantDigits:9}).format;
const form = ref(empty());
const input = ref<HTMLInputElement>();
const message = ref('');
const query = ref('');
const reading = ref(false);
const pipes = computed(() => pipesOf(props.document));
const choices = computed(() => extensions(pipes.value, form.value.route));
const options = computed(() => choices.value.filter(o => o.label.toLowerCase().includes(query.value)));
const path = computed(() => trace(pipes.value, form.value.route));
const preview = computed(() => {
  try { return {point: locate(pipes.value, form.value)}; }
  catch (e) { return {reason:(e as Error).message}; }
});
let generation = 0;
watch(form, () => { message.value = ''; }, {deep:true,flush:'sync'});
watch([identity, () => props.document], () => {
  generation++;
  reading.value = false;
  form.value = empty();
  query.value = '';
}, {flush:'sync'});
onUnmounted(() => { generation++; });

function filter(text: string, update: (fn: () => void) => void) {
  update(() => { query.value = text.trim().toLowerCase(); });
}
function add(option: {leg:Leg}) {
  if (!option || reading.value) return;
  const route = [...form.value.route, option.leg];
  const last = trace(pipes.value, route).segments.at(-1)!;
  form.value.route = route;
  if (route.length === 1) form.value.distance_km = last.end / 2000;
  query.value = '';
}
function save() {
  try {
    const data = encodeExercise(props.document, form.value);
    downloadBlob(new Blob([data], {type:'application/json'}), 'exercice-rupture.json');
  } catch (e) { message.value = (e as Error).message; }
}
async function load() {
  const file = input.value?.files?.[0];
  if (!file || !input.value) return;
  input.value.value = '';
  reading.value = true;
  const ticket = ++generation;
  try {
    if (file.size > maxExerciseBytes) throw new Error('La fiche dépasse 64 Kio.');
    const text = await file.text();
    if (ticket !== generation) return;
    form.value = decodeExercise(props.document, text);
    message.value = 'Fiche relue sur cette révision. Contrôler les hypothèses avant de la partager.';
  } catch (e) {
    if (ticket === generation) message.value = 'Fiche refusée. Saisie inchangée. ' +
      (e instanceof SyntaxError ? 'JSON invalide.' : (e as Error).message);
  } finally { if (ticket === generation) reading.value = false; }
}
</script>

<style scoped>
section { overflow-wrap:anywhere; }
.inputs { display:grid; grid-template-columns:repeat(auto-fit, minmax(min(100%, 240px), 1fr)); gap:12px; }
</style>
