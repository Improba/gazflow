<template>
  <section class="q-pa-md" data-testid="characteristic-pipe-study" aria-label="Étude de la conduite isolée">
    <p class="text-body2">
      Calcul par caractéristiques pour une conduite horizontale de gaz parfait, initialement au repos et obturée à l’aval.
      La fermeture amont est définitive. Cette étude est indépendante du calcul réseau.
    </p>
    <p v-if="!canEditStudies" class="text-caption text-grey-4">Le calcul est réservé aux rôles Édition et Administration.</p>
    <q-btn type="button" flat no-caps icon="science" color="cyan-3" label="Charger l’exemple de fermeture"
      :disable="running" @click="draft = exampleCharacteristicPipe()" />
    <q-banner v-if="error" class="bg-red-10 text-red-1 q-mt-sm" role="alert">{{ error }}</q-banner>

    <q-form novalidate class="q-mt-md" @submit="run">
      <fieldset :disabled="running">
        <legend>Calcul</legend>
        <div class="pipe-fields">
          <q-input v-model.number="draft.duration" label="Horizon du calcul" suffix="s" type="number" step="any"
            dark outlined dense :disable="running" data-testid="pipe-duration" />
          <q-input v-model.number="draft.cells" label="Nombre de mailles" type="number" step="1"
            dark outlined dense :disable="running" data-testid="pipe-cells" />
          <q-input v-model.number="draft.step" label="Pas maximal" suffix="s" type="number" step="any"
            dark outlined dense :disable="running" data-testid="pipe-max-step" />
        </div>
      </fieldset>

      <fieldset :disabled="running">
        <legend>Fermeture et limite aval</legend>
        <div class="pipe-fields">
          <q-select v-model="draft.closure" :options="closureOptions" emit-value map-options label="Commande de fermeture"
            dark outlined dense :disable="running" />
          <q-input v-if="draft.closure === 'below'" v-model.number="draft.closurePressure" label="Seuil de fermeture aval"
            hint="Contrôle à chaque fin de pas." suffix="bar abs"
            type="number" step="any" dark outlined dense :disable="running" data-testid="pipe-closure-pressure" />
          <q-input v-if="draft.closure === 'at'" v-model.number="draft.closureTime" label="Instant de fermeture programmé"
            suffix="s" type="number" step="any" dark outlined dense :disable="running" />
          <q-input v-model.number="draft.minimumPressure" label="Limite basse de pression aval"
            hint="Borne utilisée pour la décision de pression." suffix="bar abs"
            type="number" step="any" dark outlined dense :disable="running" data-testid="pipe-pressure-limit" />
        </div>
      </fieldset>

      <q-expansion-item label="Conduite, gaz et profil amont" dense dark class="q-mb-md">
        <div class="q-pt-sm">
          <fieldset :disabled="running">
            <legend>Paramètres physiques</legend>
            <div class="pipe-fields">
              <q-input v-model.number="draft.length" label="Longueur de la conduite" suffix="m" type="number" step="any"
                dark outlined dense :disable="running" />
              <q-input v-model.number="draft.diameter" label="Diamètre intérieur" suffix="m" type="number" step="any"
                dark outlined dense :disable="running" />
              <q-input v-model.number="draft.roughness" label="Rugosité" suffix="m" type="number" step="any"
                dark outlined dense :disable="running" />
              <q-input v-model.number="draft.initialPressure" label="Pression au repos" suffix="bar abs" type="number" step="any"
                dark outlined dense :disable="running" />
              <q-input v-model.number="draft.temperature" label="Température du gaz" suffix="K" type="number" step="any"
                dark outlined dense :disable="running" />
              <q-input v-model.number="draft.gasConstant" label="Constante spécifique du gaz" suffix="J/(kg·K)"
                type="number" step="any" dark outlined dense :disable="running" />
              <q-toggle v-model="draft.friction" label="Frottement de Nikuradse" dark :disable="running" />
            </div>
          </fieldset>

          <fieldset :disabled="running">
            <legend>Pression amont imposée</legend>
            <p class="text-caption text-grey-4 q-mb-sm">À 0 s, la consigne est la pression au repos. Les points suivants sont reliés par rampes linéaires.</p>
            <div v-for="(point, index) in draft.source" :key="index" class="pipe-source-row">
              <q-input v-model.number="point.time" :label="`Instant de la consigne ${index + 2}`" suffix="s" type="number"
                step="any" dark outlined dense :disable="running" />
              <q-input v-model.number="point.pressure" :label="`Pression de la consigne ${index + 2}`" suffix="bar abs"
                type="number" step="any" dark outlined dense :disable="running" />
              <q-btn type="button" flat round icon="remove_circle_outline" :aria-label="`Retirer la consigne ${index + 2}`"
                :disable="running || draft.source.length <= 1" @click="draft.source.splice(index, 1)" />
            </div>
            <q-btn type="button" flat no-caps icon="add" color="cyan-3" label="Ajouter une consigne amont"
              :disable="running || draft.source.length >= maxPipeSourcePoints - 1"
              @click="draft.source.push({ time: null, pressure: null })" />
          </fieldset>

          <q-input v-model="draft.profiles" label="Instants des profils à exporter" suffix="s"
            hint="Facultatif. Séparer les instants par des espaces." dark outlined dense :disable="running" />
        </div>
      </q-expansion-item>

      <q-btn type="submit" color="primary" no-caps icon="play_arrow" label="Calculer la conduite isolée"
        :loading="running" :disable="running || !canEditStudies" />
    </q-form>

    <section v-if="report" class="q-mt-lg" aria-labelledby="pipe-result-title" aria-live="polite">
      <h2 id="pipe-result-title" ref="resultHeading" tabindex="-1" class="text-h6 q-my-none">Résultat de la conduite isolée</h2>
      <p class="q-my-sm" data-testid="pipe-pressure-verdict" :data-margin-pa="report.summary.marginPa"
        :data-compliant="report.summary.marginPa >= 0"
        :class="report.summary.marginPa < 0 ? 'text-red-3' : 'text-green-3'">
        <strong>{{ report.summary.marginPa < 0 ? 'Refus pour pression aval insuffisante' : 'Limite basse de pression respectée' }}</strong>
        <span> · Marge {{ signed(report.summary.marginPa) }} Pa</span>
      </p>
      <figure v-if="chart" class="pipe-chart" data-testid="pipe-chart">
        <figcaption class="text-weight-medium">Marge de pression aval (Pa)</figcaption>
        <div class="pipe-axis"><span>{{ signed(chart.high) }}</span><span>{{ signed(chart.low) }}</span></div>
        <svg viewBox="0 0 400 112" preserveAspectRatio="none" aria-hidden="true">
          <line x1="0" x2="400" :y1="chart.zero" :y2="chart.zero" stroke="#ffab91" />
          <line v-if="chart.action !== null" :x1="chart.action" :x2="chart.action" y1="0" y2="112"
            stroke="#e1e9fa" stroke-dasharray="4 4" data-testid="pipe-marker" />
          <polyline :points="chart.points" fill="none" stroke="#55ddcd" stroke-width="2.5" />
        </svg>
        <div class="pipe-times"><span>0 s</span><span>{{ number(report.summary.final.t) }} s</span></div>
        <p class="text-caption q-ma-none">
          <span class="text-deep-orange-3">Trait horizontal</span> · limite aval
          <span v-if="chart.action !== null"> · Pointillés verticaux à la fermeture</span>
        </p>
      </figure>
      <dl class="pipe-fields pipe-indicators">
        <div>
          <dt>Premier relevé sous la limite</dt>
          <dd data-testid="pipe-breach" :data-seconds="report.summary.firstBelowS ?? undefined">
            {{ report.summary.firstBelowS === null ? 'Aucun' : `${number(report.summary.firstBelowS)} s` }}
          </dd>
        </div>
        <div>
          <dt>Pression aval minimale</dt>
          <dd data-testid="pipe-pressure-minimum" :data-pa="report.summary.minimum.pressurePa"
            :data-seconds="report.summary.minimum.timeS">
            {{ pressure(report.summary.minimum.pressurePa) }} à {{ number(report.summary.minimum.timeS) }} s
          </dd>
        </div>
        <div>
          <dt>Pression aval finale</dt><dd>{{ pressure(report.summary.final.outlet_pa) }}</dd>
        </div>
        <div>
          <dt>Instant d’action</dt>
          <dd data-testid="pipe-action" :data-seconds="report.summary.actionS ?? undefined">
            {{ report.summary.actionS === null ? 'Aucune fermeture' : `${number(report.summary.actionS)} s` }}
          </dd>
        </div>
        <div>
          <dt>Stock initial</dt>
          <dd data-testid="pipe-initial-stock" :data-kg="report.result.initial_mass_kg">{{ number(report.result.initial_mass_kg) }} kg</dd>
        </div>
        <div>
          <dt>Stock final</dt>
          <dd data-testid="pipe-final-stock" :data-kg="report.summary.final.mass">{{ number(report.summary.final.mass) }} kg</dd>
        </div>
      </dl>
      <q-expansion-item label="Série temporelle" dense dark>
        <q-table flat bordered dense dark :rows="report.result.samples" :columns="columns" row-key="t"
          :rows-per-page-options="[10, 25, 50]" class="q-my-sm" title="Pression aval, débit amont et stock" />
      </q-expansion-item>
      <q-btn type="button" flat no-caps icon="download" label="Exporter le dossier conduite" class="q-mt-sm" @click="exportReport" />
    </section>
  </section>
</template>

<script setup lang="ts">
import type { QTableColumn } from 'quasar';
import { computed, nextTick, onUnmounted, ref, shallowRef, watch } from 'vue';
import { canEditStudies, identity } from 'src/services/access';
import { apiV2, type CharacteristicPipeRun, type CharacteristicPipeStep } from 'src/services/apiV2';
import {
  exampleCharacteristicPipe, maxPipeSourcePoints, prepareCharacteristicPipe, summarizeCharacteristicPipe,
} from 'src/utils/characteristicPipeStudy';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';

const draft = ref(exampleCharacteristicPipe());
const report = shallowRef<ReturnType<typeof prepareCharacteristicPipe> & {
  result: CharacteristicPipeRun; summary: ReturnType<typeof summarizeCharacteristicPipe>;
}>();
const inFlight = shallowRef<AbortController>();
const error = ref('');
const resultHeading = ref<HTMLElement>();
const running = computed(() => inFlight.value !== undefined);
const chart = computed(() => {
  const study = report.value;
  if (!study) return null;
  const { request, result, summary, minimumPa } = study;
  const initial = request.pipe.p0_pa - minimumPa;
  const low = Math.min(0, summary.marginPa);
  const high = result.samples.reduce((a, s) => Math.max(a, s.outlet_pa - minimumPa), Math.max(0, initial));
  const x = (t: number) => t / summary.final.t * 400;
  const y = (p: number) => high === low ? 56 : 5 + (high - p) / (high - low) * 102;
  const values = result.samples.map(s => `${x(s.t)},${y(s.outlet_pa - minimumPa)}`);
  return {
    low, high, zero: y(0), action: summary.actionS === null ? null : x(summary.actionS),
    points: [`0,${y(initial)}`, ...values].join(' '),
  };
});
const closureOptions = [
  { label: 'Sur seuil de pression aval', value: 'below' },
  { label: 'À un instant fixé', value: 'at' },
  { label: 'Sans fermeture', value: 'never' },
];
const formatter = new Intl.NumberFormat('fr-FR', { maximumSignificantDigits: 10 });
const number = (value: number) => formatter.format(value);
const signed = (value: number) => value.toLocaleString('fr-FR', { maximumSignificantDigits: 5, signDisplay: 'exceptZero' });
const pressure = (value: number) => `${number(value / 1e5)} bar abs`;
const columns: QTableColumn<CharacteristicPipeStep>[] = [
  { name: 'time', label: 'Instant (s)', field: 't', format: number, align: 'right' },
  { name: 'pressure', label: 'Pression aval (bar abs)', field: 'outlet_pa', format: value => number(value / 1e5), align: 'right' },
  { name: 'flow', label: 'Débit amont (kg/s)', field: 'flow', format: number, align: 'right' },
  { name: 'mass', label: 'Stock (kg)', field: 'mass', format: number, align: 'right' },
];

function clearResult() {
  inFlight.value?.abort();
  inFlight.value = undefined;
  report.value = undefined;
  error.value = '';
}

watch(draft, clearResult, { deep: true, flush: 'sync' });
watch(identity, () => { draft.value = exampleCharacteristicPipe(); }, { flush: 'sync' });
onUnmounted(clearResult);

async function run() {
  const session = identity.value;
  if (!session || !canEditStudies.value || running.value) return;
  clearResult();
  const operation = new AbortController();
  inFlight.value = operation;
  try {
    const prepared = prepareCharacteristicPipe(draft.value);
    const result = await apiV2.simulateCharacteristicPipe(prepared.request, operation.signal);
    if (identity.value !== session || operation.signal.aborted) return;
    report.value = { ...prepared, result, summary: summarizeCharacteristicPipe(result, prepared.request, prepared.minimumPa) };
    await nextTick();
    if (report.value?.result === result && !operation.signal.aborted) resultHeading.value?.focus();
  } catch (failure) {
    if (identity.value === session && !operation.signal.aborted) error.value = formatApiError(failure);
  } finally {
    if (inFlight.value === operation) inFlight.value = undefined;
  }
}

function exportReport() {
  if (!report.value || !identity.value) return;
  const { request, result, minimumPa } = report.value;
  const content = JSON.stringify({
    schema_version: 'gazflow-characteristic-pipe/v1', request, minimum_outlet_pa_abs: minimumPa, result,
  }, null, 2);
  downloadBlob(new Blob([content], { type: 'application/json' }), 'gazflow-conduite-isolee.json');
}
</script>

<style scoped>
fieldset { min-width: 0; border: 0; padding: 0; margin: 0 0 1rem; }
legend { padding: 0; margin-bottom: .4rem; font-weight: 600; }
.pipe-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 12rem), 1fr)); gap: .5rem 1rem; }
.pipe-source-row { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto; gap: .5rem; margin-bottom: .5rem; }
.pipe-chart { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: .3rem .6rem; margin: 1rem 0; }
.pipe-chart figcaption, .pipe-chart p { grid-column: 1 / -1; }
.pipe-chart svg { width: 100%; height: 7rem; background: #0c1926; border-radius: .25rem; }
.pipe-chart line, .pipe-chart polyline { vector-effect: non-scaling-stroke; }
.pipe-axis, .pipe-times { display: flex; justify-content: space-between; font-size: .8rem; color: #b7c7da; }
.pipe-axis { flex-direction: column; text-align: right; max-width: 6rem; overflow-wrap: anywhere; }
.pipe-times { grid-column: 2; }
.pipe-indicators { margin: .75rem 0; }
.pipe-indicators dt { font-weight: 600; }
.pipe-indicators dd { margin: 0; }
@media (max-width: 480px) {
  .pipe-source-row { grid-template-columns: minmax(0, 1fr) auto; }
  .pipe-source-row > :first-child { grid-column: 1 / -1; }
}
</style>
