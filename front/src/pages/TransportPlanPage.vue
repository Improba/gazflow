<template>
  <q-page padding class="transport-page">
    <div class="page-heading">
      <div>
        <h1 class="text-h5 q-my-none">Plan de transport J/J+1</h1>
        <p class="text-body2 text-grey-4 q-my-xs">Préparer des variantes de conduite depuis un état complet daté et deux nominations.</p>
      </div>
      <q-file :model-value="null" accept=".json,application/json" label="Ouvrir un dossier de plan"
        outlined dense dark :disable="busy" @update:model-value="file => openPlan(file as File | null)" />
    </div>

    <q-banner v-if="error" dense class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <p v-if="!canEditStudies" class="text-caption text-grey-4">
      Le rejeu des plans est réservé aux rôles Édition et Administration. La préparation, l’export et la relecture restent accessibles.
    </p>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-card-section class="q-gutter-md">
        <h2 class="text-h6 q-my-none">Référence et coupure</h2>
        <div class="form-grid">
          <q-select v-model="networkId" :options="networkIds" label="Réseau du plan" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="id => selectNetwork(id)" />
          <q-file :model-value="null" accept=".json,application/json" label="État complet daté" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="file => loadInitial(file as File | null)" />
          <q-file :model-value="null" accept=".json,application/json" label="Nomination J" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="file => loadNomination(file as File | null, 0)" />
          <q-file :model-value="null" accept=".json,application/json" label="Nomination J+1" outlined dense dark
            :disable="!!baseline || busy" @update:model-value="file => loadNomination(file as File | null, 1)" />
        </div>
        <ul v-if="initial || nominations.some(Boolean)" class="q-my-xs q-pl-md">
          <li v-if="initial">État du {{ initial.time_utc }} · {{ initial.source }}</li>
          <li v-for="file in consideredNominations" :key="file.id">
            {{ file.id }} · {{ file.source }} · {{ file.from_utc }} à {{ file.until_utc }}
          </li>
        </ul>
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
        <p class="text-caption text-grey-4 q-my-none">Une renomination prend effet à la coupure. Sans fichier de remplacement, la variante conserve les nominations de référence.</p>
        <article v-for="(variant, index) in variants" :key="variant.id" class="variant">
          <div class="form-grid">
            <q-input v-model="variant.label" :label="`Nom de la variante ${index + 1}`" outlined dense dark :disable="busy" />
            <q-input v-model="variant.source" :label="`Origine du changement ${index + 1}`" maxlength="64"
              outlined dense dark :disable="busy" />
            <q-file :model-value="null" accept=".json,application/json" :label="`Renomination ${index + 1}`" outlined dense dark :disable="busy"
              @update:model-value="file => loadReplacement(variant, file as File | null)" />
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
        <q-markup-table flat bordered dense dark role="region" aria-label="Comparaison des variantes du plan">
          <thead><tr><th>Plan</th><th>État du calcul</th><th>Stock final</th><th>Énergie d’entraînement</th><th>Contraintes observées</th><th>Coût</th></tr></thead>
          <tbody>
            <tr v-for="entry in executions" :key="entry.id">
              <th scope="row">{{ entry.label }}<small>{{ entry.id }}</small></th>
              <td>{{ entry.outcome ? runStatus(entry.outcome.status) : queueState(entry.state) }}
                <small v-if="entry.fromDossier">Résultat déclaré dans le dossier</small>
                <small v-if="entry.error" class="text-amber-3">{{ entry.error }}</small></td>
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
              </td>
              <td>Indisponible</td>
            </tr>
          </tbody>
        </q-markup-table>
        <p class="text-caption q-mb-none text-grey-4">Énergie estimée par trapèzes sur les sorties disponibles. Le stock final requiert un état publié à la fin de J+1.</p>
      </q-card-section>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { canEditStudies } from 'src/services/access';
import { computed, onMounted, onUnmounted, ref, shallowRef } from 'vue';
import type { NetworkDocument, StudyJob, TransientRequest, TransientResponse, TransientStep } from 'src/services/apiV2';
import { apiV2 } from 'src/services/apiV2';
import { gasDayBounds, localCandidates } from 'src/utils/gasDay';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';
import { batchRun, elapsed, number, runStatus, verifiedLimits } from 'src/utils/transientComparison';
import { constraintRows, type ConstraintRow } from 'src/utils/transientAnalysis';
import {
  planOutcome, planRequest, readInitial, readNomination, twoGasDays, utcText,
  type Change, type InitialFile, type NominationFile, type Outage, type Plan, type PlanDay, type Variant,
} from 'src/utils/transportPlan';
import GasDayEditor from 'src/components/transient/GasDayEditor.vue';
import PlanOperations from 'src/components/transient/PlanOperations.vue';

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
  error?: string;
};
type Dossier = { schema_version: 'gazflow-transport-dossier/v1'; plan: Plan; executions: Entry[] };

const networkIds = ref<string[]>([]);
const networkId = ref<string>();
const network = shallowRef<NetworkDocument>();
const day = ref<PlanDay>();
const initial = shallowRef<InitialFile>();
const nominations = ref<[NominationFile | undefined, NominationFile | undefined]>([undefined, undefined]);
const commands = ref<Change[]>([]);
const outages = ref<Outage[]>([]);
const cut = ref(0);
const baseline = shallowRef<Plan>();
const variants = ref<Variant[]>([]);
const executions = ref<Entry[]>([]);
const executionPlan = shallowRef<Plan>();
const busy = ref(false);
const error = ref('');
const lifetime = new AbortController();
const consideredNominations = computed(() => nominations.value.filter(file => !!file));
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
    if (selected === networkRead) network.value = value;
  } catch (failure) { if (selected === networkRead) showFailure(failure); }
}
async function loadInitial(file: File | null) {
  if (!file) return;
  error.value = '';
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

function seal() {
  const [first, second] = nominations.value;
  if (!network.value || !day.value || !initial.value || !first || !second) return;
  error.value = '';
  try {
    const frozen = clone<Plan>({
      schema_version: 'gazflow-transport-plan/v1', network_id: network.value.network_id,
      network_sha256: network.value.network_sha256, day: day.value, cut_s: cut.value,
      initial: initial.value, nominations: [first, second], commands: commands.value, outages: outages.value, variants: [],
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
async function outputs(id: string): Promise<TransientStep[]> {
  const steps: TransientStep[] = [];
  let after = 0;
  while (!lifetime.signal.aborted) {
    const page = await apiV2.readStudyBlocks(id, after, lifetime.signal);
    for (const piece of page.blocks) steps.push(...piece.block.outputs);
    if (page.next_after == null) return steps;
    if (page.next_after <= after) throw new Error('Pagination incohérente de la file de calcul.');
    after = page.next_after;
  }
  return steps;
}
async function complete(entry: Entry, stationList: string[], submitted?: StudyJob) {
  try {
    const job = await waitJob(entry.id, submitted);
    entry.state = job.status;
    entry.input_sha256 = job.input_sha256;
    const report = job.result;
    if (job.status !== 'completed' || !report || !('model_stamp' in report)) {
      if (report && 'reason' in report) entry.error = report.reason;
      return;
    }
    const plan = executionPlan.value;
    if (plan && report.model_stamp.network_sha256 !== plan.network_sha256) {
      throw new Error('Empreinte réseau du résultat différente du plan gelé.');
    }
    const steps = await outputs(entry.id);
    entry.report = report;
    entry.outcome = planOutcome(report, steps, entry.request, stationList);
    entry.fromDossier = false;
    const run = batchRun({ ...report, accepted_steps: steps }, job.network_id);
    entry.diagnostics = constraintRows(network.value ? verifiedLimits(run, network.value) : run);
    entry.error = report.reason;
  } catch (failure) {
    if (!lifetime.signal.aborted) entry.error = formatApiError(failure);
  }
}
async function runPlans() {
  const document = network.value;
  if (!canEditStudies.value || !document || busy.value) return;
  error.value = '';
  try {
    const plan = snapshot();
    const staged = [{ label: 'Référence', request: planRequest(plan, document) },
      ...plan.variants.map(variant => ({ label: variant.label.trim() || 'Variante', request: planRequest(plan, document, variant) }))];
    executions.value = staged.map(entry => ({ ...entry, id: `c10-${crypto.randomUUID()}`, state: 'pending' }));
    executionPlan.value = plan;
    busy.value = true;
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
async function refresh() {
  if (busy.value) return;
  busy.value = true;
  try { await Promise.all(executions.value.map(entry => complete(entry, stationIds.value))); }
  finally { busy.value = false; }
}
function stockDelta(entry: Entry) {
  const reference = executions.value[0];
  return entry.id !== reference?.id && entry.outcome?.finalStock != null && reference?.outcome?.finalStock != null
    ? entry.outcome.finalStock - reference.outcome.finalStock : undefined;
}
function queueState(state: Entry['state']) {
  return { pending: 'Préparé', queued: 'En file', running: 'En cours', completed: 'Terminé',
    cancelled: 'Annulé', failed: 'Échec' }[state];
}

function downloadPlan(calculated: boolean) {
  try {
    const plan = calculated && executionPlan.value ? executionPlan.value : snapshot();
    const sameVersion = JSON.stringify(plan) === JSON.stringify(executionPlan.value);
    const dossier: Dossier = {
      schema_version: 'gazflow-transport-dossier/v1', plan,
      executions: sameVersion ? clone(executions.value) : [],
    };
    downloadBlob(new Blob([JSON.stringify(dossier, null, 2)], { type: 'application/json' }), `plan-transport-${plan.day.date}.json`);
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
    for (const variant of plan.variants) {
      if (typeof variant.id !== 'string' || typeof variant.label !== 'string' || typeof variant.source !== 'string'
        || !Array.isArray(variant.commands) || !Array.isArray(variant.outages)) {
        throw new Error('Données de variante incomplètes dans le dossier.');
      }
    }
    if (!networkIds.value.includes(plan.network_id)) networkIds.value = [...networkIds.value, plan.network_id];
    networkId.value = plan.network_id;
    network.value = document;
    day.value = plan.day;
    initial.value = plan.initial;
    nominations.value = plan.nominations;
    cut.value = plan.cut_s;
    commands.value = clone(plan.commands);
    outages.value = clone(plan.outages);
    variants.value = clone(plan.variants);
    baseline.value = clone({ ...plan, variants: [] });
    executionPlan.value = input.executions.length ? clone(plan) : undefined;
    executions.value = input.executions.map(entry => ({ ...entry, fromDossier: true }));
  } catch (failure) { showFailure(failure); }
  finally { busy.value = false; }
}

onMounted(async () => {
  try {
    networkIds.value = (await apiV2.listNetworks(lifetime.signal)).networks.map(item => item.id);
    if (networkIds.value.length) {
      networkId.value = networkIds.value[0];
      await selectNetwork(networkId.value);
    }
  } catch (failure) { showFailure(failure); }
});
onUnmounted(() => lifetime.abort());
</script>

<style scoped>
.transport-page { max-width: 90rem; margin-inline: auto; }
.transport-page > * + * { margin-top: 1rem; }
.page-heading { display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: .75rem; }
.form-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr)); gap: .65rem; }
.variant { border: 1px solid #3b505b; padding: .8rem; border-radius: .45rem; }
th, td { text-align: left; vertical-align: top; }
th small, td small { display: block; opacity: .8; }
</style>
