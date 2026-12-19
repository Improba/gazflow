<template>
  <div class="q-pa-md">
    <p>
      Étude autonome d’un réservoir idéal à volume fixe et à température constante. Le calcul se limite au réservoir et aux débits saisis.
      La tenue se mesure jusqu’au premier contact avec une limite de stock ou de débit.
    </p>
    <p v-if="!canEditStudies" class="text-caption text-grey-4">
      Le calcul est réservé aux rôles Édition et Administration.
    </p>
    <div class="reservoir-tools">
      <q-file :model-value="null" accept=".json,application/json" label="Rouvrir les paramètres du réservoir"
        dark outlined dense :disable="busy" @update:model-value="file => openFile(file as File | null)" />
      <q-btn type="button" flat no-caps icon="science" label="Charger le témoin R05" :disable="busy" @click="loadExample" />
    </div>
    <p v-if="notice" class="text-caption text-grey-4 q-mt-sm" role="status">{{ notice }}</p>
    <q-banner v-if="error" class="bg-red-10 text-red-1 q-mt-sm" role="alert">{{ error }}</q-banner>

    <q-form novalidate class="q-mt-md" @submit="run">
      <fieldset :disabled="busy">
        <legend>Hypothèses du réservoir</legend>
        <div class="reservoir-fields">
          <q-input v-for="field in reservoirFields" :key="field.key" v-model.number="draft[field.key]"
            type="number" step="any" :label="field.label" :suffix="field.unit" dark outlined dense :disable="busy" />
        </div>
      </fieldset>

      <fieldset :disabled="busy">
        <legend>Enveloppe de capacité</legend>
        <p class="text-caption text-grey-4 q-mb-sm">
          Saisir les stocks par ordre croissant. Le premier fixe le plancher, le dernier le plafond.
        </p>
        <div v-for="(point, index) in draft.envelope" :key="index" class="reservoir-row">
          <p>Point {{ index + 1 }}</p>
          <div class="reservoir-fields">
            <q-input v-for="field in envelopeFields" :key="field.key" v-model.number="point[field.key]"
              type="number" step="any" :label="field.label" :aria-label="`${field.label} · point ${index + 1}`"
              :suffix="field.unit" dark outlined dense :disable="busy" />
            <q-btn v-if="draft.envelope.length > 2" flat round type="button" icon="remove_circle_outline"
              :aria-label="`Retirer le point ${index + 1}`" :disable="busy" @click="draft.envelope.splice(index, 1)" />
          </div>
        </div>
        <q-btn flat no-caps type="button" color="cyan-3" icon="add" label="Ajouter un point de capacité"
          :disable="busy" @click="draft.envelope.push(newEnvelopePoint())" />
      </fieldset>

      <fieldset :disabled="busy">
        <legend>Phases successives</legend>
        <p class="text-caption text-grey-4 q-mb-sm">Débits demandés constants par phase. Saisir zéro pour une coupure.</p>
        <div v-for="(phase, index) in draft.phases" :key="index" class="reservoir-row">
          <p>Phase {{ index + 1 }}</p>
          <div class="reservoir-fields">
            <q-input v-for="field in phaseFields" :key="field.key" v-model.number="phase[field.key]"
              type="number" step="any" :label="field.label" :aria-label="`${field.label} · phase ${index + 1}`"
              :suffix="field.unit" dark outlined dense :disable="busy" />
            <q-btn v-if="draft.phases.length > 1" flat round type="button" icon="remove_circle_outline"
              :aria-label="`Retirer la phase ${index + 1}`" :disable="busy" @click="draft.phases.splice(index, 1)" />
          </div>
        </div>
        <q-btn flat no-caps type="button" color="cyan-3" icon="add" label="Ajouter une phase"
          :disable="busy" @click="draft.phases.push(newReservoirPhase())" />
      </fieldset>

      <q-btn type="submit" color="primary" icon="play_arrow" label="Calculer la tenue" no-caps
        :loading="running" :disable="busy || !canEditStudies" />
    </q-form>

    <section v-if="report" aria-labelledby="reservoir-result" class="q-mt-lg" aria-live="polite">
      <h2 id="reservoir-result" ref="resultHeading" tabindex="-1" class="text-h6 q-my-none">Résultat du réservoir autonome</h2>
      <p class="text-caption text-grey-4 q-mb-sm">Horizon calculé de {{ seconds(report.summary.time) }}.</p>
      <dl class="reservoir-fields reservoir-indicators">
        <div>
          <dt>Temps de tenue</dt>
          <dd data-testid="reservoir-hold" :data-seconds="report.summary.contact?.time_s ?? report.summary.time">
            {{ report.summary.contact ? seconds(report.summary.contact.time_s) : `Au moins ${seconds(report.summary.time)}` }}
          </dd>
        </div>
        <div>
          <dt>Stock final</dt><dd>{{ kilograms(report.summary.final.inventory_kg) }}</dd>
        </div>
        <div>
          <dt>Variation du stock</dt>
          <dd data-testid="reservoir-variation" :data-kg="report.summary.variation">
            {{ report.summary.variation > 0 ? '+' : '' }}{{ kilograms(report.summary.variation) }}
          </dd>
        </div>
        <div>
          <dt>Déficit de soutirage cumulé</dt>
          <dd data-testid="reservoir-deficit" :data-kg="report.summary.deficit">{{ kilograms(report.summary.deficit) }}</dd>
        </div>
      </dl>
      <p v-if="report.summary.contact" class="q-mb-sm" data-testid="reservoir-contact">
        {{ report.summary.stockContact ? 'Saturation du stock' : 'Premier contact avec une capacité de débit' }}
        à {{ seconds(report.summary.contact.time_s) }} · {{ report.summary.contact.constraints.map(item => constraintLabels[item]).join(', ') }}.
        Intervalle de restitution de {{ number(report.summary.contact.earliest_s) }} à {{ seconds(report.summary.contact.latest_s) }}.
        Le premier contact peut précéder un manque de livraison.
      </p>
      <p v-else class="q-mb-sm" data-testid="reservoir-contact">Aucune contrainte atteinte sur l’horizon calculé.</p>
      <p class="text-caption text-grey-4 q-mb-sm">
        Pression de {{ pressure(report.result.initial.pressure_pa_abs) }} au départ à
        {{ pressure(report.summary.final.pressure_pa_abs) }} en fin de calcul.
        Injection non admise cumulée de {{ kilograms(report.summary.refusedInjection) }}.
      </p>

      <details>
        <summary>Détail des phases</summary>
        <q-markup-table flat bordered dense dark class="q-my-sm" role="region" aria-label="Bilan par phase" tabindex="0">
          <thead>
            <tr>
              <th scope="col">Phase</th><th scope="col">Fin (s)</th><th scope="col">Stock (kg)</th>
              <th scope="col">Pression (bar abs)</th><th scope="col">Injecté (kg)</th><th scope="col">Livré (kg)</th>
              <th scope="col">Injection non admise (kg)</th><th scope="col">Déficit de soutirage (kg)</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(phase, index) in report.result.phases" :key="index">
              <th scope="row">{{ index + 1 }}</th><td>{{ number(phase.end_time_s) }}</td>
              <td>{{ number(phase.state.inventory_kg) }}</td><td>{{ number(phase.state.pressure_pa_abs / 1e5) }}</td>
              <td>{{ number(phase.injected_kg) }}</td><td>{{ number(phase.withdrawn_kg) }}</td>
              <td>{{ number(phase.unaccepted_injection_kg) }}</td><td>{{ number(phase.unserved_withdrawal_kg) }}</td>
            </tr>
          </tbody>
        </q-markup-table>
      </details>
      <q-btn flat no-caps type="button" icon="download" label="Exporter le dossier réservoir" class="q-mt-sm"
        :disable="busy" @click="exportReport" />
    </section>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onUnmounted, ref, shallowRef, watch } from 'vue';
import { canEditStudies, identity } from 'src/services/access';
import { apiV2, type ReservoirRun, type ReservoirStudy } from 'src/services/apiV2';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';
import {
  blankReservoir, constraintLabels, envelopeFields, exampleReservoir, newEnvelopePoint, newReservoirPhase,
  phaseFields, readReservoirFile, reservoirFields, reservoirFormat, reservoirRequest, summarizeReservoir,
} from 'src/utils/reservoirStudy';

const draft = ref(blankReservoir());
const report = shallowRef<{ request: ReservoirStudy; result: ReservoirRun; summary: ReturnType<typeof summarizeReservoir> }>();
const error = ref('');
const notice = ref('');
const running = ref(false);
const reading = ref(false);
const busy = computed(() => running.value || reading.value);
const lifetime = new AbortController();
const resultHeading = ref<HTMLElement>();
const formatter = new Intl.NumberFormat('fr-FR', { maximumSignificantDigits: 10 });
const number = (value: number) => formatter.format(value);
const seconds = (value: number) => `${number(value)} s`;
const kilograms = (value: number) => `${number(value)} kg`;
const pressure = (value: number) => `${number(value / 1e5)} bar abs`;

watch(draft, () => {
  report.value = undefined;
  error.value = '';
  notice.value = '';
}, { deep: true, flush: 'sync' });

onUnmounted(() => lifetime.abort());

function loadExample() {
  draft.value = exampleReservoir();
  notice.value = 'Témoin synthétique chargé.';
}

async function openFile(file: File | null) {
  const session = identity.value;
  if (!file || busy.value || !session) return;
  report.value = undefined;
  error.value = '';
  notice.value = '';
  reading.value = true;
  try {
    const request = readReservoirFile(await file.text());
    if (identity.value !== session || lifetime.signal.aborted) return;
    draft.value = request;
    notice.value = 'Paramètres relus. Lancer le calcul pour obtenir les résultats de cette séance.';
  } catch (failure) {
    if (identity.value === session && !lifetime.signal.aborted) error.value = formatApiError(failure);
  } finally { reading.value = false; }
}

async function run() {
  const session = identity.value;
  if (!session || !canEditStudies.value || busy.value) return;
  report.value = undefined;
  notice.value = '';
  error.value = '';
  running.value = true;
  try {
    const request = reservoirRequest(draft.value);
    const result = await apiV2.simulateReservoir(request, lifetime.signal);
    if (identity.value !== session || lifetime.signal.aborted) return;
    report.value = { request, result, summary: summarizeReservoir(result, request.phases.length) };
    await nextTick();
    if (identity.value === session && !lifetime.signal.aborted && report.value?.result === result) {
      resultHeading.value?.focus();
    }
  } catch (failure) {
    if (identity.value === session && !lifetime.signal.aborted) error.value = formatApiError(failure);
  } finally { running.value = false; }
}

function exportReport() {
  if (!report.value || !identity.value) return;
  const { request, result } = report.value;
  const content = JSON.stringify({ schema_version: reservoirFormat, request, result }, null, 2);
  downloadBlob(new Blob([content], { type: 'application/json' }), 'gazflow-reservoir.json');
}
</script>

<style scoped>
.reservoir-tools { display: flex; flex-wrap: wrap; align-items: start; gap: .5rem; }
.reservoir-tools > :first-child { flex: 1 1 16rem; }
fieldset { min-width: 0; border: 0; padding: 0; margin: 0 0 1rem; }
legend { padding: 0; margin-bottom: .4rem; font-weight: 600; }
.reservoir-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 12rem), 1fr)); gap: .5rem 1rem; }
.reservoir-row { margin-bottom: .5rem; }
.reservoir-row p { margin: 0 0 .25rem; font-size: .85rem; }
.reservoir-row .q-btn { justify-self: start; }
.reservoir-indicators { margin: .75rem 0; }
.reservoir-indicators dt { font-weight: 600; }
.reservoir-indicators dd { margin: 0; }
</style>
