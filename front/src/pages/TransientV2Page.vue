<template>
  <q-page padding class="transient-page">
    <div class="page-heading">
      <div>
        <h1 class="text-h5 q-my-none">Étude transitoire</h1>
        <p class="text-body2 text-grey-4 q-mb-none q-mt-xs">Simuler une journée et comparer ses variantes.</p>
      </div>
      <q-btn flat no-caps icon="folder_open" label="Archives" :to="{ name: 'exports' }" />
    </div>

    <p v-if="!canEditStudies" class="text-caption text-grey-4">Le calcul et le rejeu ZIP sont réservés aux rôles Édition et Administration. Les résultats restent consultables et comparables.</p>
    <p v-else-if="identity?.protected" class="text-caption text-grey-4">En mode protégé, les résultats apparaissent à la fin du calcul.</p>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-form @submit="run">
        <q-card-section class="row q-col-gutter-md">
          <div class="col-12">
            <h2 class="text-h6 q-my-none">{{ reference ? 'Préparer la variante' : 'Préparer la journée' }}</h2>
          </div>
          <div v-if="network?.network_sha256 === odreNetworkHash" class="col-12">
            <q-banner dense class="demo-banner">
              Journée ODRÉ du 14 mars 2025 sur la conduite fictive du banc.
              <template #action>
                <q-btn flat no-caps color="cyan-3" icon="science" label="Charger la journée ODRÉ"
                  :disable="busy" @click="loadOdre" />
              </template>
            </q-banner>
          </div>
          <q-select v-model="draft.networkId" :options="networkIds" label="Réseau" dark outlined
            class="col-12 col-sm-6" :disable="busy" @update:model-value="chooseNetwork" />
          <q-select v-if="!draft.activeDay" v-model="draft.pressureNode" :options="nodeIds" label="Nœud à pression imposée" dark outlined
            class="col-12 col-sm-6" :disable="busy || !nodeIds.length" />
          <ActiveDayPicker :network="network" :applied="draft.activeDay" :busy="busy"
            @apply="applyActiveDay" @reset="resetDraft" />
          <template v-if="!draft.activeDay">
          <q-input v-model.number="draft.pressureBar" type="number" step="any" min="0" label="Pression initiale"
            suffix="bar abs" dark outlined class="col-12 col-sm-4" :disable="busy" />
          <q-input :model-value="duration" type="number" step="any" min="0" label="Durée"
            suffix="s" dark outlined class="col-12 col-sm-4" :disable="busy || !!draft.day"
            @update:model-value="value => draft.duration = Number(value)" />
          <q-input v-model.number="draft.outputCount" type="number" step="1" min="1" :max="maxOutputCount"
            label="Résultats à conserver" placeholder="Tous les pas" stack-label clearable
            :hint="outputHint" dark outlined class="col-12 col-sm-4" :disable="busy" />
          <GasDayEditor v-model="draft.day" class="col-12" :disabled="busy" />
          </template>
        </q-card-section>

        <template v-if="!draft.activeDay">
        <q-separator dark />
        <TransientTimeline v-model="draft.schedule" :network="network?.network"
          :day="draft.day" :duration="duration" :disabled="busy" />

        <q-separator dark />
        <q-card-section class="row q-col-gutter-md">
          <div class="col-12"><h3 class="text-subtitle1 q-my-none">Demande au cours de la journée</h3></div>
          <q-select v-model="draft.demandNode" :options="demandNodes" label="Nœud de soutirage" clearable dark outlined
            class="col-12 col-sm-6" :disable="busy || !demandNodes.length"
            @update:model-value="seedDemand" />
          <q-select v-if="draft.demandNode" v-model="draft.mode" :options="demandModes" label="Transitions"
            emit-value map-options dark outlined class="col-12 col-sm-6" :disable="busy" />
          <template v-if="draft.demandNode">
            <div class="col-12 demand-grid">
              <div v-for="(point, index) in draft.points" :key="index" class="demand-row">
                <q-input v-model.number="point.time" type="number" label="Temps écoulé" suffix="s"
                  :aria-label="`Temps écoulé de la consigne ${index + 1}`"
                  min="0" :max="duration" step="any" dark outlined dense :disable="busy || index === 0" />
                <q-input v-model.number="point.flow" type="number" label="Demande" suffix="kg/s"
                  :aria-label="`Demande de la consigne ${index + 1}`" min="0" step="any" dark outlined dense :disable="busy" />
                <q-btn flat round icon="remove_circle_outline" type="button" :disable="busy || index === 0"
                  :aria-label="`Retirer la consigne ${index + 1}`" @click="draft.points.splice(index, 1)" />
              </div>
              <q-btn flat color="cyan-3" icon="add" label="Ajouter une consigne" type="button"
                :disable="busy" @click="addDemand" />
            </div>
            <p v-if="draft.mode === 'centered'" class="col-12 text-caption text-grey-4 q-mb-none">
              Le changement est réparti sur 5 min avant et 5 min après l’instant saisi.
            </p>
          </template>
        </q-card-section>

        <q-expansion-item label="Options avancées" icon="tune" dark>
          <q-card-section class="q-gutter-md">
            <q-input v-model="draft.initialJson" type="textarea" label="Autres conditions initiales (JSON)" dark outlined
              :disable="busy" hint="Par exemple les commandes fixes de stations." />
            <q-input v-model="draft.profilesJson" type="textarea" label="Autres profils aux frontières (JSON)" dark outlined
              :disable="busy" hint="Le soutirage saisi dans le formulaire prend la priorité pour son nœud." />
            <q-input v-model="draft.modelJson" type="textarea" label="Modèle et recettes d’injection (JSON)"
              dark outlined :disable="busy" hint="Options du modèle, du solveur ou de transport." />
          </q-card-section>
        </q-expansion-item>
        </template>

        <q-separator dark />
        <q-card-actions>
          <q-btn type="submit" icon="play_arrow" color="primary" :label="reference ? 'Calculer la variante' : 'Calculer la journée'"
            :disable="!canRun || busy" :loading="busy" />
        </q-card-actions>
      </q-form>
    </q-card>

    <q-card v-if="reference" flat bordered class="bg-dark text-grey-2">
      <q-card-section class="reference-heading">
        <div>
          <h2 class="text-subtitle1 q-my-none">Référence retenue</h2>
          <div v-if="reference.draft?.activeDay" class="text-body2">
            {{ reference.draft.activeDay.campaign }} · {{ reference.draft.activeDay.label }}
            <span v-if="reference.draft.activeDay.candidate"> · Réglage {{ reference.draft.activeDay.candidate }}</span>
          </div>
          <div class="text-caption text-grey-4">{{ reference.run.networkId || 'Réseau archivé' }} · {{ reference.run.runId }}</div>
        </div>
        <div class="row q-gutter-xs">
          <q-btn v-if="reference.draft" outline color="cyan-3" icon="content_copy" label="Dupliquer la journée" no-caps
            :disable="busy" @click="duplicateReference" />
          <q-btn flat icon="close" label="Retirer la référence" no-caps :disable="busy" @click="reference = undefined" />
        </div>
      </q-card-section>
      <q-card-section v-if="reference.draft" class="q-pt-none">
        <div class="text-body2">Configuration du formulaire</div>
        <ul v-if="differences.length" class="q-my-none q-pl-lg text-caption text-grey-4">
          <li v-for="(difference, index) in differences" :key="index">{{ difference }}</li>
        </ul>
        <div v-else class="text-caption text-grey-4">Entrées identiques à la référence.</div>
      </q-card-section>
      <q-card-section v-else class="q-pt-none text-caption text-grey-4">
        Les entrées de cette référence archivée ne sont pas disponibles dans le formulaire.
      </q-card-section>
    </q-card>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-card-section class="row q-col-gutter-sm items-center">
        <q-file v-model="archiveFile" accept=".zip,application/zip,.json,application/json" dark outlined dense
          class="col-12 col-sm" clearable label="Fichier de résultats JSON ou dossier d’étude ZIP" :disable="busy" />
        <div class="col-auto">
          <q-btn flat color="cyan-3" :icon="archiveIsZip ? 'replay' : 'folder_open'"
            :label="archiveIsZip ? 'Rejouer le ZIP' : 'Lire les résultats'" no-caps
            :disable="!archiveFile || busy || (archiveIsZip && !canEditStudies)" @click="openFile" />
        </div>
      </q-card-section>
    </q-card>

    <section v-if="active" ref="results" class="results" aria-label="Résultats de l’étude">
      <q-banner v-if="submitted?.activeDay && !busy" class="demo-banner"
        :data-run="active.runId" :data-status="active.status" :data-count="active.acceptedCount">
        <strong>{{ submitted.activeDay.campaign }} · {{ submitted.activeDay.label }}</strong>
        <div v-if="submitted.activeDay.candidate" class="text-caption">Réglage {{ submitted.activeDay.candidate }}</div>
        <div v-if="active.steps.length">
          {{ active.steps.at(-1)?.time_s === 86400 ? 'Stock final' : 'Dernier stock connu' }}
          de {{ number(active.steps[active.steps.length - 1].linepack_kg) }} kg.
        </div>
        <div v-else class="text-body2">
          Aucun état publié pour {{ active.runId }}. Stock et comparaison indisponibles.
        </div>
        <ul v-if="activeIssues.length" role="alert" class="text-amber-3 q-my-xs q-pl-md">
          <li v-for="issue in activeIssues" :key="issue">{{ issue }}</li>
        </ul>
        <div v-if="active.steps.length" class="text-caption">
          <template v-if="submitted.activeDay.campaign === 'B14'">Les neuf études du premier banc ont été refusées. </template>
          Comparer le diagnostic de départ, le stock et les limites internes des conduites avec le rapport du banc correspondant.
        </div>
      </q-banner>
      <TransientComparison v-if="reference && reference.run.runId !== active.runId && !busy && active.steps.length"
        :reference="reference.run" :variant="active" :differences="appliedDifferences" />
      <q-card v-else-if="!busy" flat bordered class="bg-dark text-grey-2">
        <q-card-section><TransientSummary title="Résultat du calcul" :run="active" /></q-card-section>
      </q-card>

      <TransientAnalysis v-if="!busy && !emptyDay" :run="active">
        <template #default="{ step }">
          <HydraulicResultsV2 :pressure="step.pressure_pa_abs" :temperature="step.temperature_k"
            :mass-flow="step.outlet_mass_flow_kg_s" :normal-flow="step.outlet_normal_flow_m3_s" outlet
            :reference="active.referenceConditions"
            :energy="step.outlet_energy_flow_w" :quality="step.quality?.node_properties" :modes="step.element_modes"
            :stations="step.compressor_stations" />
        </template>
      </TransientAnalysis>
      <q-card flat bordered class="bg-dark text-grey-2">
        <q-card-section v-if="busy" aria-live="polite">
          <div class="text-subtitle1">Intégration en cours</div>
          <div class="text-caption text-grey-4">{{ active.steps.length }} sorties publiées</div>
        </q-card-section>
        <q-card-actions v-if="!busy">
          <q-btn v-if="active.steps.length" flat color="cyan-3" icon="bookmark" label="Retenir comme référence" no-caps
            :disable="reference?.run.runId === active.runId" @click="keepReference" />
          <q-btn v-if="serverRun && studyAvailability === 'available'" flat icon="archive"
            label="Dossier d’étude ZIP" no-caps :loading="exporting"
            @click="download(active.runId, true)" />
          <div v-if="serverRun && studyAvailability === 'absent'" class="text-caption text-grey-4">
            Dossier d’étude indisponible pour cette exécution.
          </div>
          <div v-else-if="serverRun && studyAvailability === 'unknown'" class="text-caption text-grey-4">
            Disponibilité du dossier d’étude inconnue.
          </div>
          <q-btn v-if="serverRun" flat icon="download" label="Résultat JSON" no-caps :disable="exporting"
            @click="download(active.runId, false)" />
        </q-card-actions>
      </q-card>
    </section>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue';
import { canEditStudies, identity } from 'src/services/access';
import { useRoute } from 'vue-router';
import { centralRampFactors, odreModel, odreNetworkHash } from 'src/fixtures/odre/central-ramp';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import TransientComparison from 'src/components/TransientComparison.vue';
import TransientSummary from 'src/components/TransientSummary.vue';
import TransientAnalysis from 'src/components/transient/TransientAnalysis.vue';
import ActiveDayPicker from 'src/components/transient/ActiveDayPicker.vue';
import { activeDayIssues, requireActiveRevision, type ActiveDayDraft } from 'src/utils/activeDay';
import GasDayEditor from 'src/components/transient/GasDayEditor.vue';
import TransientTimeline from 'src/components/transient/TransientTimeline.vue';
import {
  apiV2, connectTransient, type NetworkCatalog, type NetworkDocument, type StreamTerminal, type StreamTicket,
  type StudyAvailability,
  type TransientResponse, type TransientStep,
} from 'src/services/apiV2';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';
import { maxOutputCount } from 'src/utils/transientOutputs';
import { demandModes } from 'src/utils/transientDemand';
import { emptySchedule } from 'src/utils/transientSchedule';
import { buildTransientRequest, copyDraft, inputDifferences, plannedDuration } from 'src/utils/transientDraft';
import {
  batchRun, departureCheck, elapsed, number, verifiedLimits, type ComparisonRun,
} from 'src/utils/transientComparison';

const route = useRoute();
const catalog = ref<NetworkCatalog>();
const network = shallowRef<NetworkDocument>();
function blankDraft(): ActiveDayDraft {
  return {
    pressureBar: 60, duration: 86400, outputCount: 24, mode: 'step', points: [],
    initialJson: '{}', profilesJson: '{}', modelJson: '', schedule: emptySchedule(),
  };
}
const draft = ref<ActiveDayDraft>(blankDraft());
const submitted = shallowRef<ActiveDayDraft>();
const submittedNetwork = shallowRef<NetworkDocument>();
const submittedOrigin = shallowRef<TransientResponse['calendar_origin']>();
const reference = shallowRef<{ run: ComparisonRun; draft?: ActiveDayDraft }>();
const opened = shallowRef<{ response: TransientResponse; run: ComparisonRun; server: boolean }>();
const archiveFile = ref<File | null>(null);
const steps = ref<TransientStep[]>([]);
const error = ref('');
const busy = ref(false);
const exporting = ref(false);
const studyAvailability = ref<StudyAvailability | 'checking'>('checking');
const results = ref<HTMLElement>();
const ticket = ref<StreamTicket>();
const terminal = ref<StreamTerminal>();
let socket: WebSocket | undefined;
let selection = 0;
const lifetime = new AbortController();

const networkIds = computed(() => catalog.value?.networks.map(item => item.id) ?? []);
const nodeIds = computed(() => network.value?.network.nodes.map(node => node.id) ?? []);
const demandNodes = computed(() => nodeIds.value.filter(node => node !== draft.value.pressureNode));
const duration = computed(() => plannedDuration(draft.value));
const outputHint = computed(() => {
  const { outputCount } = draft.value;
  if (!outputCount) return 'Laisser vide pour conserver tous les pas.';
  if (outputCount === 1) return 'État final uniquement.';
  if (!Number.isInteger(outputCount) || outputCount < 1 || outputCount > maxOutputCount) return 'Entier de 1 à 10 000.';
  return duration.value > 0 ? `Un résultat toutes les ${elapsed(duration.value / outputCount)}, état final inclus.` : '';
});
const canRun = computed(() => {
  const input = draft.value;
  return canEditStudies.value && !!input.networkId && nodeIds.value.includes(input.pressureNode ?? '')
    && Number.isFinite(input.pressureBar) && input.pressureBar > 0
    && Number.isFinite(duration.value) && duration.value > 0;
});
const active = computed<ComparisonRun | undefined>(() => {
  if (opened.value) return opened.value.run;
  if (!ticket.value || !submitted.value) return undefined;
  const result: ComparisonRun = {
    runId: ticket.value.run_id,
    networkId: submitted.value.networkId,
    networkHash: ticket.value.model_stamp.network_sha256,
    modelStamp: ticket.value.model_stamp,
    calendarOrigin: submittedOrigin.value,
    steps: steps.value,
    status: terminal.value?.status ?? (busy.value ? 'running' : 'stream_interrupted'),
    reason: terminal.value?.reason,
    summary: terminal.value?.summary,
    equilibrium: departureCheck(terminal.value?.initial_equilibrium),
    events: terminal.value?.events,
    monitoring: terminal.value?.conditional_monitoring,
    eventActions: Object.fromEntries((submitted.value.schedule?.conditional ?? []).map(event => [event.id.trim(), event.command.element])),
    eventUnits: Object.fromEntries((submitted.value.schedule?.conditional ?? []).map(event => [
      event.id.trim(), event.measure === 'node_pressure' ? 'Pa abs' : 'kg/s',
    ])),
    referenceConditions: ticket.value.model_stamp.model_options.reference_conditions,
    acceptedCount: terminal.value?.accepted_step_count,
    lastAcceptedTime: terminal.value?.last_accepted_time_s,
    requestedEnd: submitted.value.duration,
  };
  return submittedNetwork.value ? verifiedLimits(result, submittedNetwork.value) : result;
});
const activeIssues = computed(() => submitted.value?.activeDay && active.value && !busy.value
  ? activeDayIssues(submitted.value.activeDay, active.value) : []);
const emptyDay = computed(() => !!submitted.value?.activeDay && !busy.value && !active.value?.steps.length);
const serverRun = computed(() => opened.value?.server ?? !!terminal.value);
const archiveIsZip = computed(() => /\.zip$/i.test(archiveFile.value?.name ?? '') || archiveFile.value?.type === 'application/zip');

watch([() => active.value?.runId, serverRun], async ([runId, isServerRun], _, onCleanup) => {
  studyAvailability.value = 'checking';
  if (!runId || !isServerRun) return;
  // A terminal stream is emitted only after atomic persistence. Older saved runs may lack a ZIP.
  if (!opened.value && !emptyDay.value) {
    studyAvailability.value = 'available';
    return;
  }
  const availability = new AbortController();
  onCleanup(() => availability.abort());
  try {
    const result = await apiV2.studyAvailability(runId, availability.signal);
    if (!availability.signal.aborted) studyAvailability.value = result;
  } catch {
    if (!availability.signal.aborted) studyAvailability.value = 'unknown';
  }
});

// Bring completed and interrupted calculations into view below the schedule editor.
watch(() => busy.value ? undefined : active.value?.runId, id => {
  if (id) results.value?.scrollIntoView({ block: 'start' });
}, { flush: 'post' });

function compareInputs(original: ActiveDayDraft, next: ActiveDayDraft, revisions: { original: string; next?: string }) {
  if (original.activeDay && next.activeDay && original.networkId === next.networkId && revisions.original === revisions.next) {
    const before = original.activeDay;
    const after = next.activeDay;
    return before.fileDigest === after.fileDigest && before.campaign === after.campaign && before.variant === after.variant ? [] : [
      `${before.campaign} · ${before.label} → ${after.campaign} · ${after.label}`,
      ...(before.fileDigest !== after.fileDigest ? ['Le fichier de consignes a changé.'] : []),
      after.description,
    ];
  }
  return inputDifferences(original, next, revisions);
}

const differences = computed(() => reference.value?.draft
  ? compareInputs(reference.value.draft, draft.value, {
    original: reference.value.run.networkHash, next: network.value?.network_sha256,
  }) : []);
const appliedDifferences = computed(() => reference.value?.draft && submitted.value
  ? compareInputs(reference.value.draft, submitted.value, {
    original: reference.value.run.networkHash, next: active.value?.networkHash,
  }) : undefined);

function applyActiveDay(input: ActiveDayDraft) {
  draft.value = input;
  error.value = '';
}

function resetDraft() {
  draft.value = { ...blankDraft(), networkId: network.value?.network_id,
    pressureNode: network.value?.network.nodes.find(n => n.kind === 'entry')?.id };
  error.value = '';
}

async function chooseNetwork(id: string, reset = true) {
  const request = ++selection;
  network.value = undefined;
  if (reset) {
    if (draft.value.activeDay) draft.value = { ...blankDraft(), networkId: id };
    draft.value.pressureNode = undefined;
    draft.value.demandNode = undefined;
    draft.value.points = [];
    draft.value.schedule = emptySchedule();
  }
  try {
    const document = await apiV2.readNetwork(id, lifetime.signal);
    if (request === selection) {
      requireActiveRevision(draft.value, document);
      network.value = document;
      draft.value.pressureNode ??= document.network.nodes.find(node => node.kind === 'entry')?.id;
    }
  } catch (failure) {
    if (request === selection && !lifetime.signal.aborted) error.value = formatApiError(failure);
  }
}

function loadOdre() {
  draft.value = {
    networkId: network.value?.network_id,
    pressureNode: 'amont',
    pressureBar: 50,
    duration: 86400,
    outputCount: 24,
    demandNode: 'aval',
    mode: 'step',
    points: centralRampFactors.map((factor, hour) => ({ time: hour * 3600, flow: 12 * factor })),
    initialJson: '{}',
    profilesJson: '{}',
    modelJson: JSON.stringify(odreModel, null, 2),
    schedule: emptySchedule(),
  };
}

function seedDemand(node: string | null) {
  if (node && !draft.value.points.length) draft.value.points = [{ time: 0, flow: '' }];
}

function addDemand() {
  const previous = draft.value.points.at(-1);
  if (!previous) return;
  const time = typeof previous.time === 'number' && previous.time + 3600 < duration.value
    ? previous.time + 3600 : '';
  draft.value.points.push({ time, flow: previous.flow });
}

function keepReference() {
  const run = active.value;
  if (!run) return;
  reference.value = { run, draft: submitted.value && copyDraft(submitted.value) };
}

async function duplicateReference() {
  if (!reference.value?.draft) return;
  draft.value = copyDraft(reference.value.draft);
  if (draft.value.networkId) await chooseNetwork(draft.value.networkId, false);
}

function clearResult() {
  opened.value = undefined;
  submitted.value = undefined;
  submittedNetwork.value = undefined;
  submittedOrigin.value = undefined;
  steps.value = [];
  terminal.value = undefined;
  ticket.value = undefined;
}

async function run() {
  const input: ActiveDayDraft = copyDraft(draft.value);
  if (!canRun.value || !input.networkId || !input.pressureNode || busy.value) return;
  const document = network.value;
  busy.value = true;
  error.value = '';
  try {
    if (input.activeDay) {
      clearResult();
      const current = await apiV2.readNetwork(input.networkId, lifetime.signal);
      if (lifetime.signal.aborted) return;
      requireActiveRevision(input, current);
    }
    const request = input.activeDay?.request ?? buildTransientRequest(input, document?.network);
    input.duration = request.duration_s;
    // A browser WebSocket cannot set Authorization. Keep the token out of the URL.
    if (identity.value?.protected) {
      const response = await apiV2.simulateTransient(request, lifetime.signal);
      if (lifetime.signal.aborted) return;
      clearResult();
      submitted.value = input;
      submittedNetwork.value = document;
      const run = batchRun(response, input.networkId);
      run.eventActions = Object.fromEntries((input.schedule?.conditional ?? []).map(event => [event.id.trim(), event.command.element]));
      run.eventUnits = Object.fromEntries((input.schedule?.conditional ?? []).map(event => [
        event.id.trim(), event.measure === 'node_pressure' ? 'Pa abs' : 'kg/s',
      ]));
      opened.value = { response, server: true, run: document ? verifiedLimits(run, document) : run };
      busy.value = false;
      return;
    }
    const started = await apiV2.startTransient(request, lifetime.signal);
    if (lifetime.signal.aborted) return;
    clearResult();
    submitted.value = input;
    submittedNetwork.value = document;
    submittedOrigin.value = request.calendar_origin;
    ticket.value = started;
    socket = connectTransient(started, message => {
      if ('step' in message) {
        steps.value.push(message.step);
      } else {
        terminal.value = message;
        busy.value = false;
      }
    }, () => {
      if (lifetime.signal.aborted) return;
      error.value = 'Flux transitoire interrompu avant le message final.';
      busy.value = false;
    });
  } catch (failure) {
    if (!lifetime.signal.aborted) {
      const detail = formatApiError(failure);
      error.value = input.activeDay ? `${input.activeDay.campaign} · ${input.activeDay.label}. Préparation du calcul refusée. ${detail}` : detail;
    }
    busy.value = false;
  }
}

async function showSaved(response: TransientResponse, server: boolean, networkId?: string) {
  if (lifetime.signal.aborted) return;
  let result = batchRun(response, networkId);
  if (networkId && networkId === network.value?.network_id) {
    result = verifiedLimits(result, network.value);
  } else if (networkId) {
    try {
      result = verifiedLimits(result, await apiV2.readNetwork(networkId, lifetime.signal));
    } catch {
      // The exact archived revision need not be installed to view its published states.
    }
  }
  if (lifetime.signal.aborted) return;
  clearResult();
  opened.value = { response, run: result, server };
}

async function openFile() {
  const selected = archiveFile.value;
  if (!selected || busy.value || (archiveIsZip.value && !canEditStudies.value)) return;
  busy.value = true;
  error.value = '';
  try {
    if (archiveIsZip.value) {
      const response = await apiV2.replayStudy(selected, lifetime.signal);
      const saved = await apiV2.readRun(response.run_id, lifetime.signal).catch(() => undefined);
      await showSaved(response, true, saved?.network_id);
    } else {
      const item = await apiV2.readSavedExport(await selected.text());
      if ('compatibility' in item) throw new Error('Cette archive historique peut être ouverte dans les Archives d’étude.');
      if (item.kind !== 'transient') throw new Error('Choisir un résultat transitoire pour la comparaison.');
      await showSaved(item.result, false, item.network_id);
    }
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
}

async function download(id: string, study: boolean) {
  if (exporting.value) return;
  exporting.value = true;
  error.value = '';
  try {
    const blob = study ? await apiV2.downloadStudy(id) : await apiV2.downloadRun(id, 'json');
    if (!lifetime.signal.aborted) downloadBlob(blob, `${id}.${study ? 'zip' : 'json'}`);
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    exporting.value = false;
  }
}

onMounted(async () => {
  try {
    catalog.value = await apiV2.listNetworks(lifetime.signal);
    draft.value.networkId = catalog.value.networks.find(item => item.recommended_demo)?.id ?? networkIds.value[0];
    if (draft.value.networkId) await chooseNetwork(draft.value.networkId);
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  }
  if (typeof route.query.run !== 'string' || lifetime.signal.aborted) return;
  busy.value = true;
  try {
    const item = await apiV2.readRun(route.query.run, lifetime.signal);
    if (item.kind !== 'transient') throw new Error('Ce calcul archivé n’est pas un transitoire.');
    await showSaved(item.result, true, item.network_id);
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
});

onUnmounted(() => {
  lifetime.abort();
  socket?.close();
});
</script>

<style scoped>
.transient-page { max-width: 90rem; margin-inline: auto; overflow-y: auto; }
.transient-page > * + * { margin-top: 1rem; }
.page-heading, .reference-heading { display: flex; justify-content: space-between; align-items: flex-start; flex-wrap: wrap; gap: .75rem; }
.demo-banner { background: #243137; border-inline-start: 2px solid #546e7a; }
.demand-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 28rem), 1fr));
  gap: .6rem 1.5rem;
}
.demand-row {
  display: grid;
  grid-template-columns: minmax(0, .7fr) minmax(0, 1.3fr) auto;
  align-items: center;
  gap: .5rem;
}
.demand-grid > button { justify-self: start; }
.reference-heading { overflow-wrap: anywhere; }
.results { scroll-margin-block-start: 1rem; }
.results > * + * { margin-top: 1rem; }
@media (max-width: 480px) {
  .demand-row { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto; gap: .25rem; }
}
</style>
