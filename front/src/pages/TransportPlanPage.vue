<template>
  <q-page padding class="transport-page gf-page">
    <div class="page-heading">
      <div>
        <h1 class="text-h5 q-my-none">Plan de transport J/J+1</h1>
        <p class="text-body2 text-grey-4 q-my-xs">Fixez le plan de référence, puis comparez les effets d’une nouvelle nomination ou d’une indisponibilité sur deux jours.</p>
      </div>
      <q-file :model-value="null" accept=".json,application/json" label="Ouvrir un dossier de plan"
        outlined dense dark :disable="busy" @update:model-value="file => openPlan(file as File | null)" />
    </div>

    <q-banner v-if="error" dense class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <p v-if="!canEditStudies" class="text-caption text-grey-4">
      Le rejeu des plans est réservé aux rôles Édition et Administration. La préparation, l’export et la relecture restent accessibles.
    </p>

    <Plan49Comparison />

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-card-section class="plan-start">
        <h2 class="text-h6 q-my-none">Référence et coupure</h2>
        <div class="form-grid plan-inputs">
          <q-select v-model="networkId" :options="networkIds" label="Réseau du plan" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="id => selectNetwork(id)" />
          <q-file :model-value="null" accept=".json,application/json" label="État de départ daté" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="file => loadInitial(file as File | null)" />
          <q-file :model-value="null" accept=".json,application/json" label="Nomination J" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="file => loadNomination(file as File | null, 0)" />
          <q-file :model-value="null" accept=".json,application/json" label="Nomination J+1" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="file => loadNomination(file as File | null, 1)" />
          <q-file :model-value="null" accept=".json,application/json" label="Prévision de soutirage datée" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="file => loadForecast(file as File | null)" />
          <q-file :model-value="null" accept=".json,application/json" label="Hypothèses de coût" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="file => loadCost(file as File | null)" />
        </div>
        <p class="text-caption text-grey-4 q-my-none">La prévision complète les nœuds sans nomination. Le calcul du coût utilise un état stationnaire daté avec suivi de la composition.</p>
        <ul v-if="initial || nominations.some(Boolean) || forecast || cost" class="q-my-xs q-pl-md">
          <li v-if="initial">
            {{ initial.estimation ? 'État estimé' : initial.initial.method === 'steady' ? 'Reconstruction stationnaire' : 'État fourni' }}
            du {{ initial.time_utc }} · {{ initial.source }}
          </li>
          <li v-if="initial?.estimation">
            Décision {{ initial.estimation.decision_utc }} · État valable jusqu’au {{ initial.estimation.valid_through_utc }}
            · Pression âgée de {{ number(pressureAgeAtDecision ?? 0) }} s à la décision
          </li>
          <li v-for="file in consideredNominations" :key="file.id">
            {{ file.id }} · {{ file.source }} · {{ file.from_utc }} à {{ file.until_utc }}
          </li>
          <li v-if="forecast">
            Prévision {{ forecast.id }} · émise le {{ forecast.issued_at_utc }} · {{ forecast.source }}
            <q-btn v-if="!baseline" flat no-caps dense icon="clear" label="Retirer la prévision" :disable="busy" @click="forecast = undefined" />
          </li>
          <li v-if="cost">
            Hypothèses de coût · {{ cost.source }}
            <q-btn v-if="!baseline" flat no-caps dense icon="clear" label="Retirer les hypothèses de coût" :disable="busy" @click="cost = undefined" />
          </li>
        </ul>
        <q-toggle v-if="initial?.estimation && forecast" v-model="useD03ForNominatedNodes" color="cyan-3"
          label="Utiliser la prévision aux nœuds couverts à la place des nominations" :disable="!!baseline || busy" />
        <GasDayEditor :model-value="day" :disabled="!!baseline || busy" @update:model-value="day = $event" />
        <q-select v-if="finalOffsets.length > 1 && day" v-model="day.finalOffset" :options="finalOffsets"
          label="Décalage UTC de la fin de J+1" outlined dense dark :disable="!!baseline || busy" />
        <p v-if="period" aria-live="polite" class="q-my-xs">
          J · {{ elapsed(period.day1) }} · J+1 · {{ elapsed(period.day2) }} · Fin {{ utcText(period.end) }}
        </p>
        <p v-else-if="calendarError" class="text-amber-3 q-my-xs">{{ calendarError }}</p>
        <div class="form-grid">
          <q-input v-model.number="cut" type="number" step="1" :min="0" :max="(period?.duration ?? 1) - 1"
            suffix="s" label="Instant de renomination" outlined dense dark :disable="!!baseline || busy" />
          <div v-if="period && Number.isInteger(cut) && cut >= 0 && cut < period.duration" class="q-pa-sm text-caption">
            Coupure {{ utcText(period.start + cut) }} · {{ cut < period.day1 ? 'J' : 'J+1' }}
          </div>
        </div>
        <PlanOperations v-if="network && period" v-model:commands="commands" v-model:outages="outages" label="référence"
          :network="network.network" :floor="0" :duration="period.duration" :disabled="!!baseline || busy" />
      </q-card-section>
      <q-card-actions>
        <q-btn v-if="!baseline" no-caps icon="lock" color="primary" label="Geler la référence et le passé"
          :disable="!ready || busy" @click="seal" />
        <template v-else>
          <span class="q-px-sm" role="status">Référence gelée jusqu’à la coupure de {{ elapsed(baseline.cut_s) }}.</span>
          <q-space />
          <q-btn no-caps flat icon="content_copy" color="cyan-3" label="Repartir d’une copie modifiable"
            :disable="busy" @click="unlock" />
        </template>
      </q-card-actions>
    </q-card>

    <q-card v-if="baseline && network && period" flat bordered class="bg-dark text-grey-2">
      <q-card-section class="q-gutter-sm">
        <div class="page-heading">
          <h2 class="text-h6 q-my-none">Variantes après la coupure</h2>
          <q-btn flat no-caps icon="add" color="cyan-3" label="Ajouter une variante" :disable="busy || variants.length >= 5" @click="addVariant()" />
        </div>
        <p class="text-caption text-grey-4 q-my-none">Une renomination prend effet à la coupure pour les nœuds qu’elle désigne. Les autres consignes sont conservées.</p>
        <article v-for="(variant, index) in variants" :key="variant.id" class="variant">
          <div class="form-grid">
            <q-input v-model="variant.label" :label="`Nom de la variante ${index + 1}`" outlined dense dark :disable="busy" />
            <q-input v-model="variant.source" :label="`Origine du changement ${index + 1}`" maxlength="64"
              outlined dense dark :disable="busy" />
            <q-file :model-value="null" accept=".json,application/json" :label="`Renomination ${index + 1}`" outlined dense dark :disable="busy"
              @update:model-value="file => loadReplacement(variant, file as File | null)" />
            <q-file v-if="cost" :model-value="null" accept=".json,application/json" :label="`Charges de transport · variante ${index + 1}`" outlined dense dark :disable="busy"
              @update:model-value="file => loadCharges(variant, file as File | null)" />
          </div>
          <div v-if="variant.charges" class="text-caption q-my-sm">
            {{ variant.charges.source }} · {{ number(variant.charges.electricity_energy_j / 3.6e9) }} MWh électriques · {{ number(variant.charges.operating_cost_eur) }} € d’exploitation
            <q-btn flat no-caps dense icon="clear" label="Retirer les charges" :disable="busy" @click="variant.charges = undefined" />
          </div>
          <div v-if="variant.nomination" class="text-caption q-my-sm">
            {{ variant.nomination.id }} · {{ variant.nomination.source }}
            <q-btn flat no-caps dense icon="clear" label="Retirer la renomination" :disable="busy" @click="variant.nomination = undefined" />
          </div>
          <PlanOperations v-model:commands="variant.commands" v-model:outages="variant.outages" :label="`variante ${index + 1}`"
            :network="network.network" :floor="baseline.cut_s" :duration="period.duration" :disabled="busy" />
          <q-btn flat no-caps dense icon="delete_outline" :label="`Retirer la variante ${index + 1}`" :disable="busy"
            @click="variants.splice(index, 1)" />
        </article>
      </q-card-section>
      <q-card-actions>
        <q-btn no-caps color="primary" icon="play_arrow" label="Rejouer les plans" :disable="busy || !canEditStudies" :loading="busy" @click="runPlans" />
        <q-btn no-caps flat color="cyan-3" icon="download" label="Exporter le dossier de plan" @click="downloadPlan(false)" />
      </q-card-actions>
    </q-card>

    <q-card v-if="executions.length" flat bordered class="bg-dark text-grey-2">
      <q-card-section class="q-gutter-sm">
        <div class="page-heading">
          <h2 class="text-h6 q-my-none">Comparaison des plans</h2>
          <div class="q-gutter-xs">
            <q-btn flat no-caps icon="refresh" label="Relire les calculs" :disable="busy" @click="refresh" />
            <q-btn flat no-caps icon="download" label="Exporter le dossier calculé" @click="downloadPlan(true)" />
          </div>
        </div>
        <p v-if="planChangedSinceReplay" class="text-amber-3 q-my-sm" role="status">
          La comparaison porte sur le dernier dossier calculé. Rejouez les plans pour appliquer vos modifications.
        </p>
        <q-markup-table flat bordered dense dark role="region" aria-label="Comparaison des variantes du plan">
          <thead><tr><th>Plan</th><th>État du calcul</th><th>Passé jusqu’à la coupure</th><th>Stock final</th><th>Énergie d’entraînement</th><th>Contraintes observées</th><th>Coût alloué</th></tr></thead>
          <tbody>
            <tr v-for="entry in executions" :key="entry.id">
              <th scope="row">{{ entry.label }}<small>{{ entry.id }}</small></th>
              <td>{{ entry.fromDossier ? 'À relire' : entry.outcome ? runStatus(entry.outcome.status) : queueState(entry.state) }}
                <small v-if="entry.fromDossier">Résultat déclaré dans le dossier</small>
                <small v-if="entry.error" class="text-amber-3">{{ entry.error }}</small>
                <template v-if="canArchive(entry) && !entry.decisionRunId">
                  <q-btn flat no-caps dense color="cyan-3" label="Archiver pour décision"
                    :disable="busy || !canEditStudies" @click="archiveForDecision(entry)" />
                  <small>Rejoue le calcul pour produire une archive à examiner.</small>
                </template>
                <div v-if="entry.decisionRunId && entry.decisionVerified" class="column items-start">
                  <q-btn flat no-caps dense color="cyan-3"
                    :to="{ name: 'exports', query: { run: entry.decisionRunId } }" :label="`Décision sur ${entry.decisionRunId}`" />
                  <q-btn flat no-caps dense color="cyan-3" label="Analyser le calcul archivé"
                    :to="{ name: 'transient', query: { run: entry.decisionRunId } }" />
                  <q-btn flat no-caps dense color="cyan-3" label="Voir le calcul sur la carte"
                    :to="{ name: 'map', query: { run: entry.decisionRunId } }" />
                </div>
                <small v-else-if="entry.decisionRunId">Archive déclarée {{ entry.decisionRunId }}</small>
              </td>
              <td v-if="entry.variantId" :data-plan-past="comparisons.get(entry.id)?.past">{{ pastLabel(entry) }}</td>
              <td v-else>Référence</td>
              <td :data-stock="entry.outcome?.finalStock">{{ entry.outcome?.finalStock == null ? 'Indisponible' : `${number(entry.outcome.finalStock)} kg` }}
                <small v-if="stockDelta(entry) != null">{{ number(stockDelta(entry)!) }} kg vs référence</small></td>
              <td :data-energy-j="entry.outcome?.driveEnergyJ">{{ entry.outcome?.driveEnergyJ == null ? 'Indisponible' : `${number(entry.outcome.driveEnergyJ / 1e6)} MJ` }}
                <small v-if="entry.outcome?.coveredSeconds">{{ elapsed(entry.outcome.coveredSeconds) }} couverts</small></td>
              <td>
                <span v-if="entry.diagnostics?.length" class="text-amber-3">{{ entry.diagnostics.length }} constat(s)</span>
                <span v-else>{{ entry.diagnostics ? 'Aucun constat publié' : 'Indisponible' }}</span>
                <small v-for="row in entry.diagnostics ?? []" :key="row.key">
                  {{ row.object?.id ?? 'Surveillance' }} · {{ row.label }} · {{ elapsed(row.time) }}
                </small>
                <q-btn v-if="entry.analysis?.steps.length" flat no-caps dense color="cyan-3" label="Examiner les sorties"
                  :aria-label="`Examiner les sorties de ${entry.label}`" :disable="busy" @click="examine(entry.id)" />
              </td>
              <td v-if="entry.report?.transport_cost?.status === 'allocated'" :data-cost-eur="entry.report.transport_cost.report.total_allocated_eur">
                {{ number(entry.report.transport_cost.report.total_allocated_eur) }} €
                <small>Dont stock final {{ number(entry.report.transport_cost.report.closing_stock.total_eur) }} €</small>
                <small v-for="(delivery, node) in entry.report.transport_cost.report.deliveries" :key="node">
                  {{ node }} · {{ number(delivery.mass_kg) }} kg · {{ number(delivery.gross_energy_j / 3.6e9) }} MWh PCS · {{ number(delivery.total_eur) }} €
                </small>
                <small v-if="entry.variantId">{{ costDifference(entry) }}</small>
              </td>
              <td v-else>Indisponible<small v-if="!entry.fromDossier">{{ unpriced(entry) }}</small></td>
            </tr>
          </tbody>
        </q-markup-table>
        <p class="text-caption q-mb-none text-grey-4">
          Énergie estimée par trapèzes sur les sorties disponibles. Le stock final requiert un état publié à la fin de J+1.
          Les montants incluent les charges déclarées. L’écart exige des livraisons comparables par client entre les sorties et des stocks de clôture comparables en masse et en énergie PCS.
        </p>
      </q-card-section>
    </q-card>
    <section v-if="examinedEntry?.analysis" aria-labelledby="plan-analysis">
      <div class="page-heading q-mb-sm">
        <div>
          <h2 id="plan-analysis" ref="analysisHeading" tabindex="-1" class="text-h6 q-my-none">
            Sorties du plan · {{ examinedEntry.label }}
          </h2>
          <p class="text-caption text-grey-4 q-my-none">Temps écoulé depuis le début de J.</p>
        </div>
        <q-btn flat no-caps label="Fermer l’analyse" @click="examinedId = undefined" />
      </div>
      <TransientAnalysis :run="examinedEntry.analysis">
        <template #default="{ step }">
          <HydraulicResultsV2 :pressure="step.pressure_pa_abs" :temperature="step.temperature_k"
            :mass-flow="step.outlet_mass_flow_kg_s" :normal-flow="step.outlet_normal_flow_m3_s" outlet
            :reference="examinedEntry?.analysis?.referenceConditions" :energy="step.outlet_energy_flow_w"
            :quality="step.quality?.node_properties" :modes="step.element_modes" :stations="step.compressor_stations" />
        </template>
      </TransientAnalysis>
    </section>
  </q-page>
</template>

<script setup lang="ts">
import { useStudyNetwork } from 'src/composables/studyNetwork';
import { canEditStudies, identity } from 'src/services/access';
import { Dialog } from 'quasar';
import { computed, markRaw, nextTick, onMounted, onUnmounted, ref, shallowRef } from 'vue';
import { onBeforeRouteLeave } from 'vue-router';
import type { NetworkDocument, StudyJob, TransientRequest, TransientResponse, TransientStep } from 'src/services/apiV2';
import { apiV2 } from 'src/services/apiV2';
import { gasDayBounds, localCandidates } from 'src/utils/gasDay';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';
import { batchRun, elapsed, number, runStatus, verifiedLimits, type ComparisonRun } from 'src/utils/transientComparison';
import { constraintRows, type ConstraintRow } from 'src/utils/transientAnalysis';
import {
  canonicalJson, planOutcome, planRequest, readChargesFile, readCostFile, readForecast, readInitial, readNomination,
  restorePlanExecutions, twoGasDays, utcText, versionedPlanRequest,
  type Change, type CostFile, type ForecastFile, type InitialFile, type NominationFile, type Outage, type Plan, type PlanDay, type Variant,
} from 'src/utils/transportPlan';
import { comparePlanCost, comparePlanHistory, includePlanBlock, type PlanEvidence } from 'src/utils/transportPlanComparison';
import GasDayEditor from 'src/components/transient/GasDayEditor.vue';
import PlanOperations from 'src/components/transient/PlanOperations.vue';
import Plan49Comparison from 'src/components/transient/Plan49Comparison.vue';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import TransientAnalysis from 'src/components/transient/TransientAnalysis.vue';

type Entry = {
  id: string;
  label: string;
  state: StudyJob['status'] | 'pending';
  request: TransientRequest;
  input_sha256?: string;
  outcome?: ReturnType<typeof planOutcome>;
  report?: Omit<TransientResponse, 'accepted_steps'>;
  diagnostics?: ConstraintRow[];
  fromDossier?: boolean;
  variantId?: string;
  boundToPlan: boolean;
  evidence?: PlanEvidence;
  analysis?: ComparisonRun;
  decisionRunId?: string;
  decisionVerified?: boolean;
  error?: string;
};
type RecordedEntry = Omit<Entry, 'boundToPlan' | 'evidence' | 'analysis'>;
type Dossier = { schema_version: 'gazflow-transport-dossier/v1'; plan: Plan; executions: RecordedEntry[] };

const { choose, remember } = useStudyNetwork();
const networkIds = ref<string[]>([]);
const networkId = ref<string>();
const network = shallowRef<NetworkDocument>();
const day = ref<PlanDay>();
const initial = shallowRef<InitialFile>();
const nominations = ref<[NominationFile | undefined, NominationFile | undefined]>([undefined, undefined]);
const forecast = shallowRef<ForecastFile>();
const useD03ForNominatedNodes = ref(false);
const cost = shallowRef<CostFile>();
const commands = ref<Change[]>([]);
const outages = ref<Outage[]>([]);
const cut = ref(0);
const baseline = shallowRef<Plan>();
const variants = ref<Variant[]>([]);
const executions = ref<Entry[]>([]);
const executionPlan = shallowRef<Plan>();
const planChangedSinceReplay = computed(() => !!executionPlan.value && (!baseline.value
  || canonicalJson({ ...baseline.value, variants: variants.value }) !== canonicalJson(executionPlan.value)));
const examinedId = ref<string>();
const examinedEntry = computed(() => executions.value.find(entry => entry.id === examinedId.value));
const analysisHeading = ref<HTMLElement>();
let savedPlan: string | undefined;
let savedCalculations = '[]';
const comparisons = computed(() => {
  const cut = executionPlan.value?.cut_s;
  const [reference, ...variants] = executions.value;
  return new Map(cut == null ? [] : variants.map(entry => [entry.id, {
    past: comparePlanHistory(cut, reference?.evidence, entry.evidence),
    cost: comparePlanCost(cut, reference?.evidence, entry.evidence),
  }] as const));
});
const busy = ref(false);
const error = ref('');
const lifetime = new AbortController();
const consideredNominations = computed(() => nominations.value.filter(file => !!file));
const pressureAgeAtDecision = computed(() => {
  const state = initial.value;
  const estimate = state?.estimation;
  return state && estimate
    ? (estimate.pressure_age_ms + Date.parse(estimate.decision_utc) - Date.parse(state.time_utc)) / 1000
    : undefined;
});
const clock = computed(() => {
  if (!day.value) return {};
  try { return { period: twoGasDays(day.value) }; }
  catch (failure) { return { error: formatApiError(failure) }; }
});
const period = computed(() => clock.value.period);
const calendarError = computed(() => clock.value.error);
const finalOffsets = computed(() => {
  const civil = day.value;
  if (!civil) return [];
  try {
    const next = gasDayBounds(civil).end.slice(0, 10);
    const end = gasDayBounds({ ...civil, date: next }).end;
    return localCandidates(end, civil.zone).map(choice => choice.offset);
  } catch { return []; }
});
const ready = computed(() => !!network.value && !!initial.value && consideredNominations.value.length === 2 && !!period.value);
const stationIds = computed(() => network.value?.network.edges.filter(edge => edge.kind === 'compressor_station').map(edge => edge.id) ?? []);
let networkRead = 0;

const clone = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T;
async function readFile(file: File): Promise<unknown> {
  if (file.size > 20_000_000) throw new Error('Le fichier dépasse 20 Mo.');
  return JSON.parse(await file.text()) as unknown;
}
function showFailure(failure: unknown) {
  if (!lifetime.signal.aborted) error.value = formatApiError(failure);
}
async function selectNetwork(id: string) {
  const selected = ++networkRead;
  network.value = undefined;
  error.value = '';
  try {
    const value = await apiV2.readNetwork(id, lifetime.signal);
    if (selected === networkRead) {
      network.value = value;
      remember(value.network_id);
    }
  } catch (failure) { if (selected === networkRead) showFailure(failure); }
}
async function loadInitial(file: File | null) {
  if (!file) return;
  error.value = '';
  initial.value = undefined;
  useD03ForNominatedNodes.value = false;
  try { initial.value = readInitial(await readFile(file)); } catch (failure) { showFailure(failure); }
}
async function loadNomination(file: File | null, index: 0 | 1) {
  if (!file) return;
  error.value = '';
  try { nominations.value[index] = readNomination(await readFile(file)); } catch (failure) { showFailure(failure); }
}
async function loadReplacement(variant: Variant, file: File | null) {
  if (!file) return;
  error.value = '';
  try { variant.nomination = readNomination(await readFile(file)); } catch (failure) { showFailure(failure); }
}
async function loadForecast(file: File | null) {
  if (!file) return;
  error.value = '';
  forecast.value = undefined;
  try { forecast.value = readForecast(await readFile(file)); } catch (failure) { showFailure(failure); }
}
async function loadCost(file: File | null) {
  if (!file) return;
  error.value = '';
  cost.value = undefined;
  try { cost.value = readCostFile(await readFile(file)); } catch (failure) { showFailure(failure); }
}
async function loadCharges(variant: Variant, file: File | null) {
  if (!file) return;
  error.value = '';
  variant.charges = undefined;
  try { variant.charges = readChargesFile(await readFile(file)); } catch (failure) { showFailure(failure); }
}

function seal() {
  const [first, second] = nominations.value;
  if (!network.value || !day.value || !initial.value || !first || !second) return;
  error.value = '';
  try {
    const frozen = clone<Plan>({
      schema_version: 'gazflow-transport-plan/v1', network_id: network.value.network_id,
      network_sha256: network.value.network_sha256, day: day.value, cut_s: cut.value,
      initial: initial.value, nominations: [first, second], forecast: forecast.value, cost: cost.value,
      useD03ForNominatedNodes: initial.value.estimation && forecast.value ? useD03ForNominatedNodes.value : undefined,
      commands: commands.value, outages: outages.value, variants: [],
    });
    planRequest(frozen, network.value);
    baseline.value = frozen;
    variants.value = [];
    addVariant('Renomination');
    addVariant('Indisponibilité');
    executions.value = [];
    executionPlan.value = undefined;
  } catch (failure) { showFailure(failure); }
}
function unlock() {
  baseline.value = undefined;
  variants.value = [];
}
function addVariant(label?: string) {
  variants.value.push({
    id: crypto.randomUUID(), label: label ?? `Variante ${variants.value.length + 1}`,
    source: '', commands: [], outages: [],
  });
}
function snapshot(): Plan {
  if (!baseline.value) throw new Error('Geler la référence avant de construire les variantes.');
  return clone({ ...baseline.value, variants: variants.value });
}

const pending = (status: StudyJob['status']) => status === 'queued' || status === 'running';
async function waitJob(id: string, start?: StudyJob): Promise<StudyJob> {
  let job = start ?? await apiV2.readStudyJob(id, lifetime.signal);
  while (pending(job.status) && !lifetime.signal.aborted) {
    await new Promise(resolve => setTimeout(resolve, 750));
    job = await apiV2.readStudyJob(id, lifetime.signal);
    const item = executions.value.find(entry => entry.id === id);
    if (item) item.state = job.status;
  }
  return job;
}
async function outputs(job: StudyJob, cut: number) {
  const steps: TransientStep[] = [];
  const history: PlanEvidence['history'] = { acceptedTimes: [], blockDigests: [], cutVerified: false };
  let after = 0;
  let count = 0;
  let acceptedCount = 0;
  let lastTime = 0;
  while (!lifetime.signal.aborted) {
    const page = await apiV2.readStudyBlocks(job.id, after, lifetime.signal);
    if (page.id !== job.id) throw new Error('Les blocs relus appartiennent à un autre calcul.');
    for (const { number, block } of page.blocks) {
      if (number !== ++count || !block.times_s.length) {
        throw new Error('Bloc incomplet dans le calcul relu.');
      }
      for (const time of block.times_s) {
        if (!Number.isFinite(time) || time <= lastTime) throw new Error('Chronologie invalide des pas acceptés.');
        lastTime = time;
        acceptedCount++;
        if (time <= cut) history.acceptedTimes.push(time);
      }
      includePlanBlock(history, cut, block);
      for (const step of block.outputs) {
        if (!block.times_s.includes(step.time_s) || step.time_s <= (steps.at(-1)?.time_s ?? 0)) {
          throw new Error('Chronologie invalide des sorties du calcul.');
        }
        steps.push(step);
      }
    }
    if (page.next_after == null) break;
    if (page.next_after <= after || page.next_after !== count) throw new Error('Pagination incohérente de la file de calcul.');
    after = page.next_after;
  }
  lifetime.signal.throwIfAborted();
  if (count !== job.block_count) throw new Error('La relecture ne couvre pas tous les blocs du calcul.');
  return { steps, acceptedCount, history };
}
async function complete(entry: Entry, stationList: string[], submitted?: StudyJob) {
  entry.report = undefined;
  entry.outcome = undefined;
  entry.diagnostics = undefined;
  entry.evidence = undefined;
  entry.analysis = undefined;
  entry.decisionVerified = false;
  entry.error = undefined;
  try {
    const job = await waitJob(entry.id, submitted);
    if (job.id !== entry.id || job.network_id !== entry.request.network_id
      || (entry.input_sha256 && job.input_sha256 !== entry.input_sha256)) {
      throw new Error('Empreinte de la requête relue différente de celle du dossier.');
    }
    entry.state = job.status;
    entry.input_sha256 = job.input_sha256;
    const report = job.result;
    if (job.status !== 'completed' || !report || !('model_stamp' in report)) {
      if (report && 'reason' in report) entry.error = report.reason;
      return;
    }
    const plan = executionPlan.value;
    if (!plan || report.model_stamp.network_sha256 !== plan.network_sha256) {
      throw new Error('Empreinte réseau du résultat différente du plan gelé.');
    }
    if (canonicalJson(report.calendar_origin) !== canonicalJson(entry.request.calendar_origin)) {
      throw new Error('Provenance du résultat différente de celle du dossier.');
    }
    const { steps, acceptedCount, history } = await outputs(job, plan.cut_s);
    if (report.accepted_step_count != null && report.accepted_step_count !== acceptedCount) {
      throw new Error('Le nombre de pas relus diffère du rapport terminal.');
    }
    const outcome = planOutcome(report, steps, entry.request, stationList);
    const run = batchRun({ ...report, accepted_steps: steps }, job.network_id);
    const analysis = network.value ? verifiedLimits(run, network.value) : run;
    const diagnostics = constraintRows(analysis);
    entry.report = report;
    entry.outcome = outcome;
    entry.diagnostics = diagnostics;
    entry.fromDossier = false;
    if (entry.boundToPlan) {
      entry.analysis = markRaw(analysis);
      entry.evidence = { request: entry.request, report, steps, history,
        hasViolations: entry.diagnostics.some(row => row.status !== 'active') };
    }
    entry.error = report.reason;
  } catch (failure) {
    if (!lifetime.signal.aborted) entry.error = formatApiError(failure);
  }
}
async function runPlans() {
  const document = network.value;
  if (!canEditStudies.value || !document || busy.value) return;
  error.value = '';
  busy.value = true;
  try {
    const plan = snapshot();
    const staged = await Promise.all([{
      label: 'Référence', request: await versionedPlanRequest(plan, document),
    }, ...plan.variants.map(async variant => ({
      label: variant.label.trim() || 'Variante', variantId: variant.id,
      request: await versionedPlanRequest(plan, document, variant),
    }))]);
    executions.value = staged.map(entry => ({ ...entry, id: `c10-${crypto.randomUUID()}`, state: 'pending', boundToPlan: true }));
    executionPlan.value = plan;
    const stations = stationIds.value;
    await Promise.all(executions.value.map(async entry => {
      try {
        const job = await apiV2.enqueueStudy({
          id: entry.id, expected_network_sha256: plan.network_sha256, request: { ...entry.request, delivery: 'batch' },
        }, lifetime.signal);
        entry.state = job.status;
        await complete(entry, stations, job);
      } catch (failure) {
        if (!lifetime.signal.aborted) {
          entry.state = 'failed';
          entry.error = formatApiError(failure);
        }
      }
    }));
  } catch (failure) { showFailure(failure); }
  finally { busy.value = false; }
}
async function archiveForDecision(entry: Entry, reopening = false) {
  const plan = executionPlan.value;
  const document = network.value;
  if ((!reopening && (!canEditStudies.value || busy.value)) || !canArchive(entry) || !plan || !document || !entry.report) return;
  error.value = '';
  busy.value = true;
  entry.decisionVerified = false;
  try {
    const variant = plan.variants.find(item => item.id === entry.variantId);
    const request = await versionedPlanRequest(plan, document, variant);
    if (JSON.stringify(request) !== JSON.stringify(entry.request)) throw new Error('La requête ne correspond pas au plan rejoué.');
    let result: TransientResponse;
    if (entry.decisionRunId) {
      const saved = await apiV2.readRun(entry.decisionRunId, lifetime.signal);
      if (saved.kind !== 'transient' || saved.network_id !== plan.network_id || saved.result.run_id !== entry.decisionRunId) {
        throw new Error('L’archive relue ne correspond pas au calcul demandé.');
      }
      result = saved.result;
    } else {
      const current = await apiV2.readNetwork(plan.network_id, lifetime.signal);
      if (current.network_sha256 !== plan.network_sha256) throw new Error('Le réseau a changé avant l’archivage.');
      result = await apiV2.simulateTransient(request, lifetime.signal);
    }
    if (result.status !== 'converged' || result.last_accepted_time_s !== request.duration_s
      || result.model_stamp.network_sha256 !== plan.network_sha256
      || JSON.stringify(result.model_stamp) !== JSON.stringify(entry.report.model_stamp)
      || result.calendar_origin?.source !== request.calendar_origin?.source
      || result.calendar_origin?.start_utc !== request.calendar_origin?.start_utc
      || result.accepted_steps.at(-1)?.linepack_kg !== entry.outcome?.finalStock) {
      throw new Error('L’archive ne correspond pas au calcul vérifié.');
    }
    entry.decisionRunId = result.run_id;
    entry.decisionVerified = true;
  } catch (failure) {
    showFailure(failure);
  } finally { if (!reopening) busy.value = false; }
}
async function refresh() {
  if (busy.value) return;
  busy.value = true;
  try {
    for (const entry of executions.value) {
      entry.evidence = undefined;
      entry.decisionVerified = false;
    }
    for (const entry of executions.value) {
      await complete(entry, stationIds.value);
      if (entry.decisionRunId) await archiveForDecision(entry, true);
    }
  }
  finally { busy.value = false; }
}
async function examine(id: string) {
  examinedId.value = id;
  await nextTick();
  analysisHeading.value?.focus();
}
function stockDelta(entry: Entry) {
  const reference = executions.value[0];
  return matchedPast(entry) && entry.outcome?.finalStock != null && reference?.outcome?.finalStock != null
    ? entry.outcome.finalStock - reference.outcome.finalStock : undefined;
}
function costDifference(entry: Entry) {
  const difference = comparisons.value.get(entry.id)?.cost;
  return difference && 'delta' in difference
    ? `${number(difference.delta)} € par rapport à la référence` : difference?.reason ?? 'Écart indisponible';
}
function pastLabel(entry: Entry) {
  const status = comparisons.value.get(entry.id)?.past;
  if (status === 'matching') return 'Tous les pas concordent jusqu’à la coupure';
  if (status === 'no-past') return 'Coupure au départ';
  if (status === 'different') return 'Passé simulé différent';
  if (entry.evidence && !entry.evidence.history.cutVerified && executionPlan.value?.cut_s) {
    return 'Passé non vérifiable à la coupure. Rejouer les plans.';
  }
  return entry.boundToPlan ? 'Vérification indisponible' : 'Dossier antérieur sans empreinte de plan';
}
function matchedPast(entry: Entry) {
  const status = comparisons.value.get(entry.id)?.past;
  return status === 'matching' || status === 'no-past';
}
function canArchive(entry: Entry) {
  return Boolean(executionPlan.value?.initial.estimation && entry.outcome?.complete && entry.evidence
    && (!entry.variantId || matchedPast(entry)));
}
function unpriced(entry: Entry) {
  const result = entry.report?.transport_cost;
  if (result?.status === 'unavailable') return {
    incomplete_horizon: 'Horizon incomplet',
    invalid_ledger: 'Bilan de transport invalide',
    unpriced_source: 'Origine sans prix',
    unclassified_withdrawal: 'Retrait hors audit',
    unbalanced_mass: 'Bilan de masse non fermé',
    no_allocation_base: 'Aucune masse à valoriser',
    arithmetic_limit: 'Montant hors domaine numérique',
  }[result.reason];
  if (!entry.request.transport_cost) return entry.request.delivery_audit ? 'Charges de variante absentes' : 'Hypothèses de coût absentes';
  return 'Valorisation non publiée';
}
function queueState(state: Entry['state']) {
  return { pending: 'Préparé', queued: 'En file', running: 'En cours', completed: 'Terminé',
    cancelled: 'Annulé', failed: 'Échec' }[state];
}

function recordedCalculations(): RecordedEntry[] {
  return executions.value.map(({
    id, label, state, request, input_sha256, outcome, report, diagnostics, variantId, decisionRunId, error,
  }) => ({ id, label, state, request, input_sha256, outcome, report, diagnostics, variantId, decisionRunId, error }));
}

function downloadPlan(calculated: boolean) {
  try {
    const plan = calculated && executionPlan.value ? executionPlan.value : snapshot();
    const version = canonicalJson(plan);
    const sameVersion = !!executionPlan.value && version === canonicalJson(executionPlan.value);
    const dossier: Dossier = {
      schema_version: 'gazflow-transport-dossier/v1', plan,
      executions: sameVersion ? recordedCalculations() : [],
    };
    downloadBlob(new Blob([JSON.stringify(dossier, null, 2)], { type: 'application/json' }), `plan-transport-${plan.day.date}.json`);
    if (baseline.value && version === canonicalJson(snapshot())) savedPlan = version;
    if (sameVersion) savedCalculations = JSON.stringify(dossier.executions);
  } catch (failure) { showFailure(failure); }
}
async function openPlan(file: File | null) {
  if (!file) return;
  busy.value = true;
  error.value = '';
  try {
    const input = await readFile(file) as Dossier;
    if (input?.schema_version !== 'gazflow-transport-dossier/v1' || input.plan?.schema_version !== 'gazflow-transport-plan/v1'
      || !Array.isArray(input.executions) || !Array.isArray(input.plan.variants)) throw new Error('Dossier de plan de transport non reconnu.');
    const plan = input.plan;
    const document = await apiV2.readNetwork(plan.network_id, lifetime.signal);
    planRequest(plan, document);
    const variantsSeen = new Set<string>();
    for (const variant of plan.variants) {
      if (typeof variant.id !== 'string' || !variant.id || variantsSeen.has(variant.id)
        || typeof variant.label !== 'string' || typeof variant.source !== 'string'
        || !Array.isArray(variant.commands) || !Array.isArray(variant.outages)) {
        throw new Error('Données de variante incomplètes dans le dossier.');
      }
      variantsSeen.add(variant.id);
    }
    const records = await restorePlanExecutions(plan, input.executions, document);
    if (!networkIds.value.includes(plan.network_id)) networkIds.value = [...networkIds.value, plan.network_id];
    ++networkRead;
    networkId.value = plan.network_id;
    network.value = document;
    remember(plan.network_id);
    day.value = plan.day;
    initial.value = plan.initial;
    nominations.value = plan.nominations;
    forecast.value = plan.forecast;
    useD03ForNominatedNodes.value = plan.useD03ForNominatedNodes ?? false;
    cost.value = plan.cost;
    cut.value = plan.cut_s;
    commands.value = clone(plan.commands);
    outages.value = clone(plan.outages);
    variants.value = clone(plan.variants);
    baseline.value = clone({ ...plan, variants: [] });
    executionPlan.value = input.executions.length ? clone(plan) : undefined;
    executions.value = records;
    examinedId.value = undefined;
    savedPlan = canonicalJson(snapshot());
    savedCalculations = JSON.stringify(recordedCalculations());
  } catch (failure) { showFailure(failure); }
  finally { busy.value = false; }
}
function hasUnsavedChanges() {
  if (!identity.value) return false;
  if (baseline.value) {
    return canonicalJson(snapshot()) !== savedPlan
      || JSON.stringify(recordedCalculations()) !== savedCalculations;
  }
  return !!(day.value || initial.value || nominations.value.some(Boolean) || forecast.value || cost.value
    || cut.value !== 0 || commands.value.length || outages.value.length || executions.value.length);
}

onBeforeRouteLeave(() => {
  if (!hasUnsavedChanges()) return true;
  return new Promise<boolean>(resolve => {
    Dialog.create({
      title: 'Quitter le plan ?',
      message: baseline.value
        ? 'Les modifications depuis le dernier export seront perdues. Restez sur la page pour exporter le dossier.'
        : 'Les données de préparation seront perdues en quittant la page.',
      ok: { label: 'Quitter le plan', color: 'primary' },
      cancel: { label: 'Rester sur le plan', flat: true },
      dark: true,
    }).onOk(() => resolve(true)).onDismiss(() => resolve(false));
  });
});

function warnBeforeUnload(event: BeforeUnloadEvent) {
  if (!hasUnsavedChanges()) return;
  event.preventDefault();
  event.returnValue = '';
}

onMounted(async () => {
  window.addEventListener('beforeunload', warnBeforeUnload);
  try {
    const { networks } = await apiV2.listNetworks(lifetime.signal);
    networkIds.value = networks.map(item => item.id);
    if (network.value) return;
    networkId.value = choose(networks);
    if (networkId.value) await selectNetwork(networkId.value);
  } catch (failure) { showFailure(failure); }
});
onUnmounted(() => {
  window.removeEventListener('beforeunload', warnBeforeUnload);
  lifetime.abort();
});
</script>

<style scoped>
.plan-start > * + * { margin-top: 16px; }
.plan-start .plan-inputs { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; }
.plan-start .plan-inputs + p { margin-top: 10px; }
@media (max-width: 640px) {
  .plan-start .plan-inputs { grid-template-columns: minmax(0, 1fr); gap: 12px; }
}
.transport-page { max-width: 90rem; margin-inline: auto; }
.transport-page > * + * { margin-top: 1rem; }
.page-heading { display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: .75rem; }
.form-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr)); gap: .65rem; }
.variant { border: 1px solid #3b505b; padding: .8rem; border-radius: .45rem; }
th, td { text-align: left; vertical-align: top; }
th small, td small { display: block; opacity: .8; }
</style>
