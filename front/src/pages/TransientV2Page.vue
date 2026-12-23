<template>
  <q-page padding class="transient-page gf-page">
    <div class="page-heading">
      <div>
        <h1 class="text-h5 q-my-none">Étude transitoire</h1>
        <p class="text-body2 text-grey-4 q-mb-none q-mt-xs">Suivez les pressions et le stock au fil du temps. Retenez un calcul comme référence pour comparer une variante.</p>
      </div>
      <q-btn flat no-caps icon="folder_open" label="Archives" :to="{ name: 'exports' }" />
    </div>

    <p v-if="!canEditStudies" class="text-caption text-grey-4">Le calcul et le rejeu ZIP sont réservés aux rôles Édition et Administration. Les résultats restent consultables et comparables.</p>
    <p v-else-if="identity?.protected" class="text-caption text-grey-4">En mode protégé, les résultats apparaissent à la fin du calcul.</p>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-expansion-item label="Autonomie d’un réservoir" caption="Étude autonome de stock" icon="inventory_2" dark>
        <ReservoirStudy />
      </q-expansion-item>
    </q-card>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-expansion-item label="Fermeture sur une conduite isolée" caption="Vérifier la pression aval et le stock après une fermeture" icon="linear_scale" dark>
        <CharacteristicPipeStudy />
      </q-expansion-item>
    </q-card>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-expansion-item label="Décharge de cuve" caption="Comparer le temps de dépressurisation selon les échanges de chaleur" icon="thermostat" dark>
        <VesselStudy />
      </q-expansion-item>
      <q-separator dark />
      <q-expansion-item label="Onde de détente en tube isolé" caption="Banc azote · suivre la pression jusqu’au premier retour à la coupure" icon="sensors" dark>
        <TubeStudy />
      </q-expansion-item>
    </q-card>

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
            @apply="applyActiveDay" @reset="resetDraft" @verified="pickerBundle = $event" />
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
            <StudyModelEditor :key="modelEditorKey" v-model="draft.modelJson" :disabled="busy || !canEditStudies"
              :has-composition="!!draft.schedule?.compositions.length" :pipe-length="singlePipeLength"
              :network-sha="network?.network_sha256" @pending="modelPending = $event" />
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
          <div v-if="modelPending && !draft.activeDay" class="full-width text-caption text-grey-4" role="status">
            Appliquer ou annuler les réglages en attente dans les paramètres physiques et numériques.
          </div>
          <q-btn type="submit" icon="play_arrow" color="primary" :label="reference ? 'Calculer la variante' : 'Calculer la journée'"
            :disable="!canRun || busy" :loading="busy" />
        </q-card-actions>
        <q-expansion-item v-if="localCatalog && !isDesktop" dark dense icon="terminal" label="Calcul en ligne de commande">
          <div class="q-pa-md text-body2">
            <q-btn type="button" dense no-caps flat color="cyan-3" icon="download" label="Télécharger calcul.json"
              :disable="!canRun || busy" @click="downloadInput" />
            <p class="q-my-sm">Depuis le répertoire du moteur avec la même version du réseau dans dat/</p>
            <code style="overflow-wrap: anywhere">gazflow-back run calcul.json &gt; resultat.json</code>
            <p class="q-mt-sm q-mb-none">Ouvrez ensuite resultat.json dans « Lire les résultats ». Le calcul local ne crée pas de dossier serveur.</p>
          </div>
        </q-expansion-item>
      </q-form>
      <template v-if="network && network.network_id === draft.networkId && canEditStudies">
        <q-separator dark />
        <RuptureExercise :key="network.network_id + ':' + network.network_sha256" :document="network" />
      </template>
    </q-card>

    <q-card v-if="reference" flat bordered class="bg-dark text-grey-2">
      <q-card-section class="reference-heading">
        <div>
          <h2 class="text-subtitle1 q-my-none">Référence retenue</h2>
          <div v-if="reference.day" class="text-body2">
            {{ reference.day.campaign }} · {{ reference.day.label }}
            <span v-if="reference.day.candidate"> · Réglage {{ reference.day.candidate }}</span>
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
      <q-card-section class="q-pt-none text-caption text-grey-4">
        Ouvrez un résultat transitoire ou le relevé de surveillance produit par <code>gazflow-back replay-shift</code>.
      </q-card-section>
      <q-card-section v-if="opened?.archived && opened.server" class="q-pt-none">
        <template v-if="canEditStudies">
          <q-file :model-value="archiveProfileFile" accept=".b14" class="col" outlined dark dense clearable
            :disable="busy" label="Fichier de consignes .b14 du dossier" @update:model-value="readArchiveProfile" />
          <p v-if="profileReading || matchingDay" role="status" class="text-caption q-my-xs">Vérification de la variante B14…</p>
          <p v-else-if="profileError || matchError" role="status" data-testid="b14-replay-unidentified"
            class="text-caption text-amber-3 q-my-xs">{{ profileError || matchError }}</p>
          <p v-else-if="!recoveredDay" class="text-caption text-grey-4 q-my-xs">
            Joindre le fichier .b14 transmis avec le dossier pour retrouver la variante et ses contrôles.
          </p>
          <q-btn v-if="matchError && !profileReading && !matchingDay" flat dense no-caps color="cyan-3"
            label="Vérifier de nouveau" :disable="busy" @click="matchAttempt++" />
        </template>
        <p v-else class="text-caption text-grey-4 q-my-none">
          L’identification B14 est disponible avec les droits de préparation d’une étude.
        </p>
      </q-card-section>
    </q-card>

    <section v-if="shift" ref="shiftPanel" aria-label="Résultat de surveillance">
      <ShiftResults :report="shift" />
    </section>
    <section v-if="active" ref="results" class="results" aria-label="Résultats de l’étude">
      <q-banner v-if="resultDay && !busy" class="demo-banner"
        :data-run="active.runId" :data-status="active.status" :data-count="active.acceptedCount">
        <strong>{{ resultDay.campaign }} · {{ resultDay.label }}</strong>
        <div v-if="resultDay.candidate" class="text-caption">Réglage {{ resultDay.candidate }}</div>
        <div v-if="resultDay.refinedSolver" class="text-caption" data-testid="b14-refined-solver">
          Précision renforcée · tolérance relative 1e-10. Les critères du banc restent les mêmes.
        </div>
        <div v-if="recoveredDay" data-testid="b14-replay-identified" class="text-caption">
          Variante retrouvée dans le fichier de consignes vérifié.
          <div>{{ resultDay.description }}</div>
          <div v-for="speed in resultDay.stationSpeeds" :key="speed.id">
            {{ speed.id }} · Consigne horaire de {{ speed.machine }} de
            {{ daySpeedRpm(Math.min(...speed.hourlyPerS)) }} à {{ daySpeedRpm(Math.max(...speed.hourlyPerS)) }} tr/min.
          </div>
          Fichier SHA-256 <code>{{ resultDay.fileDigest }}</code>
        </div>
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
          <template v-if="resultDay.campaign === 'B14'">Le premier banc, avant correction du diagnostic initial, a refusé les neuf études. </template>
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
import { useStudyNetwork } from 'src/composables/studyNetwork';
import { computed, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue';
import { canEditStudies, identity } from 'src/services/access';
import { useRoute, useRouter } from 'vue-router';
import { centralRampFactors, odreModel, odreNetworkHash } from 'src/fixtures/odre/central-ramp';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import TransientComparison from 'src/components/TransientComparison.vue';
import ShiftResults from 'src/components/transient/ShiftResults.vue';
import { readShift, type ShiftResult } from 'src/utils/shiftResults';
import TransientSummary from 'src/components/TransientSummary.vue';
import TransientAnalysis from 'src/components/transient/TransientAnalysis.vue';
import ActiveDayPicker from 'src/components/transient/ActiveDayPicker.vue';
import {
  activeDayIssues, daySpeedRpm, readActiveDays, requireActiveRevision, supportsActiveDayPrecision, type ActiveDayBundle, type ActiveDayDraft,
} from 'src/utils/activeDay';
import { replayCandidates, uniqueReplayDay } from 'src/utils/activeDayReplay';
import GasDayEditor from 'src/components/transient/GasDayEditor.vue';
import StudyModelEditor from 'src/components/transient/StudyModelEditor.vue';
import TransientTimeline from 'src/components/transient/TransientTimeline.vue';
import ReservoirStudy from 'src/components/transient/ReservoirStudy.vue';
import RuptureExercise from 'src/components/transient/RuptureExercise.vue';
import TubeStudy from 'src/components/transient/TubeStudy.vue';
import VesselStudy from 'src/components/transient/VesselStudy.vue';
import CharacteristicPipeStudy from 'src/components/transient/CharacteristicPipeStudy.vue';
import {
  apiV2, connectTransient, type NetworkCatalog, type NetworkDocument, type StreamTerminal, type StreamTicket,
  type StudyAvailability, type StudyMatchReport,
  type TransientResponse, type TransientStep,
} from 'src/services/apiV2';
import { downloadBlob, downloadCalculation } from 'src/utils/downloadBlob';
import { isDesktop } from 'src/services/desktop';
import { formatApiError } from 'src/utils/importError';
import { maxOutputCount } from 'src/utils/transientOutputs';
import { demandModes } from 'src/utils/transientDemand';
import { emptySchedule } from 'src/utils/transientSchedule';
import { buildTransientRequest, copyDraft, inputDifferences, plannedDuration } from 'src/utils/transientDraft';
import {
  batchRun, departureCheck, elapsed, number, verifiedLimits, type ComparisonRun,
} from 'src/utils/transientComparison';

const { choose, remember } = useStudyNetwork();
const route = useRoute();
const router = useRouter();
const catalog = ref<NetworkCatalog>();
const network = shallowRef<NetworkDocument>();
function blankDraft(): ActiveDayDraft {
  return {
    pressureBar: 60, duration: 86400, outputCount: 24, mode: 'step', points: [],
    initialJson: '{}', profilesJson: '{}', modelJson: '', schedule: emptySchedule(),
  };
}
const draft = ref<ActiveDayDraft>(blankDraft());
const modelPending = ref(false);
const modelEditorKey = ref(0);
watch(draft, () => {
  modelEditorKey.value++;
  modelPending.value = false;
}, { flush: 'sync' });
const singlePipeLength = computed(() => {
  const pipes = network.value?.network.edges.filter(edge => edge.kind === 'pipe') ?? [];
  return pipes.length === 1 ? pipes[0]?.length_m : undefined;
});
const submitted = shallowRef<ActiveDayDraft>();
const submittedNetwork = shallowRef<NetworkDocument>();
const submittedOrigin = shallowRef<TransientResponse['calendar_origin']>();
type ActiveDay = NonNullable<ActiveDayDraft['activeDay']>;
const reference = shallowRef<{ run: ComparisonRun; draft?: ActiveDayDraft; day?: ActiveDay }>();
const opened = shallowRef<{
  response: TransientResponse; run: ComparisonRun; server: boolean; archived?: boolean; document?: NetworkDocument;
}>();
const shift = shallowRef<ShiftResult>();
const shiftPanel = ref<HTMLElement>();
watch(shift, report => {
  if (report) shiftPanel.value?.scrollIntoView({ block: 'start' });
}, { flush: 'post' });
const archiveFile = ref<File | null>(null);
const pickerBundle = shallowRef<ActiveDayBundle>();
const archiveProfileFile = shallowRef<File | null>(null);
const archiveBundle = shallowRef<ActiveDayBundle>();
const recovered = shallowRef<{ runId: string; day: ActiveDay }>();
const profileReading = ref(false);
const profileError = ref('');
const matchingDay = ref(false);
const matchError = ref('');
const matchAttempt = ref(0);
const steps = ref<TransientStep[]>([]);
const error = ref('');
const processing = ref(false);
const loadingArchive = ref(false);
const busy = computed(() => processing.value || loadingArchive.value);
const exporting = ref(false);
const studyAvailability = ref<StudyAvailability | 'checking'>('checking');
const results = ref<HTMLElement>();
const ticket = ref<StreamTicket>();
const terminal = ref<StreamTerminal>();
let socket: WebSocket | undefined;
let fileOpening: AbortController | undefined;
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
    && (!!input.activeDay || !modelPending.value)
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
const profileBundle = computed(() => archiveProfileFile.value ? archiveBundle.value : pickerBundle.value);
const recoveredDay = computed(() => recovered.value?.runId === opened.value?.run.runId ? recovered.value?.day : undefined);
const resultDay = computed(() => submitted.value?.activeDay ?? recoveredDay.value);
const activeIssues = computed(() => resultDay.value && active.value && !busy.value
  ? activeDayIssues(resultDay.value, active.value) : []);
const emptyDay = computed(() => !!resultDay.value && !busy.value && !active.value?.steps.length);
const serverRun = computed(() => opened.value?.server ?? !!terminal.value);
const archiveIsZip = computed(() => /\.zip$/i.test(archiveFile.value?.name ?? '') || archiveFile.value?.type === 'application/zip');

watch([opened, profileBundle, canEditStudies, busy, matchAttempt], async ([run, bundle, canEdit, running], _, onCleanup) => {
  recovered.value = undefined;
  matchingDay.value = false;
  matchError.value = '';
  if (!run?.archived || !run.server || !bundle || !canEdit || running || lifetime.signal.aborted) return;
  if (!run.document || run.document.network_sha256 !== run.run.networkHash) {
    matchError.value = 'La révision archivée est indisponible pour vérifier la variante.';
    return;
  }
  const check = new AbortController();
  onCleanup(() => check.abort());
  matchingDay.value = true;
  try {
    const batches = replayCandidates(bundle, run.document);
    const reports: StudyMatchReport[] = [];
    for (const candidates of batches) {
      reports.push(await apiV2.matchStudy(run.run.runId, {
        expected_network_sha256: run.run.networkHash, candidates: candidates.map(candidate => candidate.request),
      }, check.signal));
      if (check.signal.aborted) return;
    }
    recovered.value = { runId: run.run.runId, day: uniqueReplayDay(batches, reports, run.run.networkHash) };
  } catch (failure) {
    if (!check.signal.aborted) matchError.value = formatApiError(failure);
  } finally {
    if (!check.signal.aborted) matchingDay.value = false;
  }
});

async function readArchiveProfile(file: File | null) {
  archiveProfileFile.value = file;
  archiveBundle.value = undefined;
  profileError.value = '';
  profileReading.value = !!file;
  if (!file) return;
  try {
    const bundle = await readActiveDays(file);
    if (archiveProfileFile.value === file && !lifetime.signal.aborted) archiveBundle.value = bundle;
  } catch (failure) {
    if (archiveProfileFile.value === file && !lifetime.signal.aborted) profileError.value = formatApiError(failure);
  } finally {
    if (archiveProfileFile.value === file) profileReading.value = false;
  }
}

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
    return compareDays(original.activeDay, next.activeDay);
  }
  return inputDifferences(original, next, revisions);
}

function compareDays(before: ActiveDay, after: ActiveDay) {
  const variantChanged = before.campaign !== after.campaign || before.variant !== after.variant;
  const precisionChanged = before.refinedSolver !== after.refinedSolver;
  if (before.fileDigest === after.fileDigest && !variantChanged && !precisionChanged) return [];
  return [
    ...(variantChanged ? [`${before.campaign} · ${before.label} → ${after.campaign} · ${after.label}`] : []),
    ...(before.fileDigest !== after.fileDigest ? ['Le fichier de consignes a changé.'] : []),
    ...(precisionChanged ? [`Tolérance relative du solveur · ${before.request.solver_options?.relative_tolerance} → ${after.request.solver_options?.relative_tolerance}`] : []),
    after.description,
  ];
}

const differences = computed(() => reference.value?.draft
  ? compareInputs(reference.value.draft, draft.value, {
    original: reference.value.run.networkHash, next: network.value?.network_sha256,
  }) : []);
const appliedDifferences = computed(() => {
  const stored = reference.value;
  if (!stored) return undefined;
  if (stored.day && resultDay.value && stored.run.networkHash === active.value?.networkHash) {
    return compareDays(stored.day, resultDay.value);
  }
  return stored.draft && submitted.value ? compareInputs(stored.draft, submitted.value, {
    original: stored.run.networkHash, next: active.value?.networkHash,
  }) : undefined;
});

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
      if (!route.query.run || (!loadingArchive.value && !opened.value?.archived)) remember(id);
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
  reference.value = { run, draft: submitted.value && copyDraft(submitted.value), day: resultDay.value };
}

async function duplicateReference() {
  if (!reference.value?.draft) return;
  const day = reference.value.draft.activeDay;
  if (day?.refinedSolver && pickerBundle.value?.fileDigest !== day.fileDigest) {
    error.value = 'Charger le fichier B14 v1 d’origine pour reprendre la précision renforcée.';
    return;
  }
  draft.value = copyDraft(reference.value.draft);
  if (draft.value.networkId) await chooseNetwork(draft.value.networkId, false);
}

function clearResult() {
  shift.value = undefined;
  recovered.value = undefined;
  opened.value = undefined;
  submitted.value = undefined;
  submittedNetwork.value = undefined;
  submittedOrigin.value = undefined;
  steps.value = [];
  terminal.value = undefined;
  ticket.value = undefined;
}

const localCatalog = computed(() => identity.value?.protected === false && canEditStudies.value
  && network.value?.network_id === draft.value.networkId
  && catalog.value?.networks.some(item => item.id === draft.value.networkId && item.local_catalog));

function calculationRequest(input: ActiveDayDraft, document?: NetworkDocument) {
  return input.activeDay?.request ?? buildTransientRequest(input, document?.network);
}

function verifyDay(input: ActiveDayDraft, current: NetworkDocument) {
  requireActiveRevision(input, current);
  if (input.activeDay?.refinedSolver && (!pickerBundle.value || !supportsActiveDayPrecision(pickerBundle.value, current))) {
    throw new Error('Charger le fichier B14 v1 d’origine pour utiliser la précision renforcée.');
  }
}

function downloadInput() {
  const document = network.value;
  if (!canRun.value || busy.value || !localCatalog.value || !document) return;
  error.value = '';
  try {
    const input: ActiveDayDraft = copyDraft(draft.value);
    if (input.activeDay) verifyDay(input, document);
    const request = calculationRequest(input, document);
    downloadCalculation(document.network_sha256, { kind: 'transient', request: { ...request, delivery: 'batch' } });
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

async function run() {
  const input: ActiveDayDraft = copyDraft(draft.value);
  if (!canRun.value || !input.networkId || !input.pressureNode || busy.value) return;
  const document = network.value;
  processing.value = true;
  error.value = '';
  try {
    const request = calculationRequest(input, document);
    input.duration = request.duration_s;
    clearResult();
    await replaceRunQuery();
    if (lifetime.signal.aborted) return;
    if (input.activeDay) {
      const current = await apiV2.readNetwork(input.networkId, lifetime.signal);
      if (lifetime.signal.aborted) return;
      verifyDay(input, current);
    }
    // A browser WebSocket cannot set Authorization. Keep the token out of the URL.
    if (identity.value?.protected) {
      const response = await apiV2.simulateTransient(request, lifetime.signal);
      if (lifetime.signal.aborted) return;
      submitted.value = input;
      submittedNetwork.value = document;
      const run = batchRun(response, input.networkId);
      run.eventActions = Object.fromEntries((input.schedule?.conditional ?? []).map(event => [event.id.trim(), event.command.element]));
      run.eventUnits = Object.fromEntries((input.schedule?.conditional ?? []).map(event => [
        event.id.trim(), event.measure === 'node_pressure' ? 'Pa abs' : 'kg/s',
      ]));
      opened.value = { response, server: true, run: document ? verifiedLimits(run, document) : run };
      processing.value = false;
      return;
    }
    const started = await apiV2.startTransient(request, lifetime.signal);
    if (lifetime.signal.aborted) return;
    submitted.value = input;
    submittedNetwork.value = document;
    submittedOrigin.value = request.calendar_origin;
    ticket.value = started;
    socket = connectTransient(started, message => {
      if ('step' in message) {
        steps.value.push(message.step);
      } else {
        terminal.value = message;
        processing.value = false;
      }
    }, () => {
      if (lifetime.signal.aborted) return;
      error.value = 'Flux transitoire interrompu avant le message final.';
      processing.value = false;
    });
  } catch (failure) {
    if (!lifetime.signal.aborted) {
      const detail = formatApiError(failure);
      error.value = input.activeDay ? `${input.activeDay.campaign} · ${input.activeDay.label}. Préparation du calcul refusée. ${detail}` : detail;
    }
    processing.value = false;
  }
}

async function showSaved(response: TransientResponse, server: boolean, signal: AbortSignal, networkId?: string) {
  if (signal.aborted) return;
  let result = batchRun(response, networkId);
  let document: NetworkDocument | undefined;
  if (networkId && networkId === network.value?.network_id) {
    document = network.value;
  } else if (networkId) {
    try {
      document = await apiV2.readNetwork(networkId, signal);
    } catch {
      // The exact archived revision need not be installed to view its published states.
    }
  }
  if (document) result = verifiedLimits(result, document);
  if (signal.aborted) return;
  clearResult();
  opened.value = { response, run: result, server, archived: true, document };
}

async function replaceRunQuery(runId?: string) {
  if (route.query.run !== runId) {
    await router.replace({ query: { ...route.query, run: runId }, hash: route.hash });
  }
}

async function openFile() {
  const selected = archiveFile.value;
  const zip = archiveIsZip.value;
  if (!selected || busy.value || (zip && !canEditStudies.value)) return;
  fileOpening = new AbortController();
  const { signal } = fileOpening;
  processing.value = true;
  error.value = '';
  clearResult();
  try {
    await replaceRunQuery();
    if (signal.aborted) return;
    if (zip) {
      const response = await apiV2.replayStudy(selected, signal);
      const saved = await apiV2.readRun(response.run_id, signal).catch(() => undefined);
      await showSaved(response, true, signal, saved?.network_id);
      if (!signal.aborted) await replaceRunQuery(response.run_id);
    } else {
      const content = await selected.text();
      if (signal.aborted) return;
      const replay = readShift(content);
      if (replay) {
        shift.value = replay;
        return;
      }
      const item = await apiV2.readSavedExport(content);
      if ('compatibility' in item) throw new Error('Cette archive historique peut être ouverte dans les Archives d’étude.');
      if (item.kind !== 'transient') throw new Error('Choisir un résultat transitoire pour la comparaison.');
      await showSaved(item.result, false, signal, item.network_id);
    }
  } catch (failure) {
    if (!signal.aborted) error.value = formatApiError(failure);
  } finally {
    fileOpening = undefined;
    processing.value = false;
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
    draft.value.networkId = choose(catalog.value.networks);
    if (draft.value.networkId) await chooseNetwork(draft.value.networkId);
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  }
});

watch(() => route.name === 'transient' ? route.query.run : undefined, async (runId, _, onCleanup) => {
  loadingArchive.value = false;
  const archived = opened.value?.archived && opened.value.server ? opened.value : undefined;
  if (typeof runId !== 'string' || !runId) {
    if (archived) clearResult();
    return;
  }
  // The replay already displayed this run before setting its permalink.
  if (archived?.run.runId === runId) return;

  fileOpening?.abort();
  const request = new AbortController();
  onCleanup(() => request.abort());
  loadingArchive.value = true;
  error.value = '';
  clearResult();
  try {
    const item = await apiV2.readRun(runId, request.signal);
    if (item.kind !== 'transient') throw new Error('Ce calcul archivé n’est pas un transitoire.');
    await showSaved(item.result, true, request.signal, item.network_id);
  } catch (failure) {
    if (!request.signal.aborted) error.value = formatApiError(failure);
  } finally {
    if (!request.signal.aborted) loadingArchive.value = false;
  }
}, { immediate: true });

onUnmounted(() => {
  lifetime.abort();
  fileOpening?.abort();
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
