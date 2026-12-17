<template>
  <q-page padding class="q-gutter-md">
    <h1 class="text-h5 q-mb-none">{{ title }}</h1>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-form @submit="run">
        <q-card-section v-if="!batch" class="row q-col-gutter-md">
          <q-select v-model="networkId" :options="networkIds" label="Réseau" dark outlined
            class="col-12 col-sm-6" :disable="busy" @update:model-value="reset" />
          <q-select v-if="mode === 'contingency'" :model-value="nominationId" :options="nominations"
            label="Nomination du réseau" dark outlined class="col-12 col-sm-6" :disable="busy"
            @update:model-value="selectNomination" />
        </q-card-section>
        <q-card-section class="q-gutter-md">
          <q-file v-model="inputFile" label="Ouvrir une configuration d’étude JSON" dark outlined
            accept=".json,application/json" :disable="busy" @update:model-value="loadFile" />
          <q-input v-model="input" type="textarea" :label="inputLabel" dark outlined :disable="busy"
            input-style="min-height: 16rem; font-family: monospace" />
        </q-card-section>
        <q-card-actions>
          <q-btn type="submit" color="primary" icon="play_arrow" label="Calculer"
            :disable="(!batch && !networkId) || !input.trim() || !maySubmit" :loading="busy" />
          <q-btn flat label="Enregistrer la configuration JSON" :disable="!input.trim() || busy"
            @click="saveConfiguration" />
        </q-card-actions>
        <q-card-section v-if="accessNotice" class="text-caption text-grey-4">{{ accessNotice }}</q-card-section>
      </q-form>
    </q-card>
    <q-card v-if="results.length" flat bordered class="bg-dark text-grey-2">
      <q-list dark separator>
        <q-item v-for="(outcome, index) in results" :key="index">
          <q-item-section v-if="'result' in outcome">
            <q-item-label>{{ outcome.kind }} · {{ outcome.result.status }}</q-item-label>
            <q-item-label caption>{{ outcome.result.run_id }} · pression absolue en Pa · débit en kg/s</q-item-label>
            <details class="q-mt-sm">
              <summary>Rapport et estampille</summary><pre>{{ pretty(outcome.result) }}</pre>
            </details>
          </q-item-section>
          <q-item-section v-else>
            <q-item-label>{{ outcome.kind }} · échec de la requête</q-item-label>
            <q-item-label caption>{{ outcome.reason }}</q-item-label>
          </q-item-section>
          <q-item-section v-if="'result' in outcome" side>
            <q-btn v-if="outcome.kind === 'transient'" flat no-caps icon="insights" label="Analyser le transitoire"
              :to="{ name: 'transient', query: { run: outcome.result.run_id } }" />
            <q-btn flat icon="folder_open" label="Ouvrir l’archive"
              :to="{ name: 'exports', query: { run: outcome.result.run_id } }" />
          </q-item-section>
        </q-item>
      </q-list>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { canEditStudies, canValidateNominations } from 'src/services/access';
import {
  apiV2, type CalibrationRequest, type CapacityRequest, type ComparisonRequest, type ContingencyRequest,
  type NetworkCatalog, type NovaRequest, type SavedExportView, type SteadyRequest, type TransientRequest,
} from 'src/services/apiV2';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';

const props = defineProps<{ mode: 'batch' | 'calibration' | 'contingency' | 'comparison' | 'capacity' }>();
type Draft = { kind: string; request: Record<string, unknown> };
type Report = Extract<SavedExportView, { schema_version: 'gazflow-export/v2' }>['result'];
type Outcome = { kind: string; result: Report } | { kind: string; reason: string };

const titles = {
  batch: 'Calculs par lot',
  calibration: 'Calibration',
  contingency: 'Indisponibilités N-1',
  comparison: 'Comparaison de nominations',
  capacity: 'Capacité par sortie',
};
const labels = {
  batch: 'Liste des études kind / request (JSON)',
  calibration: 'Paramètres, mesures et points de fonctionnement (JSON)',
  contingency: 'Consignes et indisponibilités (JSON)',
  comparison: 'Deux nominations et paramètres de recherche (JSON)',
  capacity: 'Nomination, sortie et paramètres de recherche (JSON)',
};
const title = computed(() => titles[props.mode]);
const inputLabel = computed(() => labels[props.mode]);
const batch = computed(() => props.mode === 'batch');
const catalog = ref<NetworkCatalog>();
const networkId = ref<string>();
const inputFile = ref<File>();
const input = ref('');
const permitted = (kind: string) => kind === 'nova' ? canValidateNominations.value : canEditStudies.value;
const maySubmit = computed(() => {
  if (!batch.value) return canEditStudies.value;
  if (canEditStudies.value && canValidateNominations.value) return true;
  if (!canEditStudies.value && !canValidateNominations.value) return false;
  try {
    const items: unknown = JSON.parse(input.value);
    return Array.isArray(items) && !!items.length && items.every(item => typeof item?.kind === 'string' && permitted(item.kind));
  } catch {
    return false;
  }
});
const accessNotice = computed(() => {
  if (!batch.value) return canEditStudies.value ? '' : 'Ce calcul est réservé aux rôles Édition et Administration.';
  if (!canEditStudies.value && !canValidateNominations.value) return 'Le rôle Lecture permet de préparer et d’exporter la configuration du lot.';
  if (!canEditStudies.value) return 'Pour le rôle Validation, le lot doit contenir uniquement des validations de nomination (nova).';
  return canValidateNominations.value ? '' : 'Les validations de nomination (nova) sont réservées aux rôles Validation et Administration.';
});
const busy = ref(false);
const error = ref('');
const results = ref<Outcome[]>([]);
const lifetime = new AbortController();
const networkIds = computed(() => catalog.value?.networks.map(item => item.id) ?? []);
const nominations = computed(() => catalog.value?.networks.find(item => item.id === networkId.value)?.nomination_ids ?? []);
const nominationId = computed(() => {
  try {
    const request = JSON.parse(input.value) as Partial<ContingencyRequest> | null;
    const id = request?.nomination?.nomination_id;
    return typeof id === 'string' ? id : undefined;
  } catch {
    return undefined;
  }
});
const search = { seed: 421, max_starts: 2, max_configurations: 4, mass_tolerance_kg_s: 1e-6 };

function pretty(value: unknown): string {
  return JSON.stringify(value, null, 2);
}

function reset() {
  const nomination = { nomination_id: nominations.value[0] ?? '', verification_pressure_node: '', verification_initial_pressure_pa_abs: 6e6 };
  const sample = canValidateNominations.value && !canEditStudies.value
    ? { kind: 'nova', request: { network_id: networkId.value ?? '', preset: 'gaz_h', nomination, search } }
    : { kind: 'steady', request: { network_id: networkId.value ?? '', preset: 'gaz_h', conditions: { pressure_pa_abs: {} } } };
  const draft = {
    batch: [sample],
    calibration: { preset: 'gaz_h', parameters: [], measurements: [], operating_points: [] },
    contingency: {
      preset: 'gaz_h', mode: 'fixed_controls', nomination,
      fixed_conditions: { pressure_pa_abs: {}, mass_injection_kg_s: {}, stations: {} }, outages: [],
    },
    comparison: { preset: 'gaz_h', first: nomination, second: nomination, search },
    capacity: { preset: 'gaz_h', nomination, search, exit_id: '', maximum_fraction: 1 },
  };
  input.value = pretty(draft[props.mode]);
}

function configuredRequest(parsed: unknown): Draft['request'] {
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    throw new Error('Saisir un objet JSON.');
  }
  return networkId.value ? { ...parsed, network_id: networkId.value } : { ...parsed };
}

function selectNomination(id: string) {
  error.value = '';
  try {
    const request = configuredRequest(JSON.parse(input.value));
    const nomination = { ...(request.nomination as ContingencyRequest['nomination']), nomination_id: id };
    delete nomination.boundaries;
    delete nomination.gaslib_scn;
    input.value = pretty({ ...request, nomination });
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

async function loadFile(file: File | null) {
  if (!file) return;
  error.value = '';
  try {
    const next = JSON.parse(await file.text());
    if (!batch.value && typeof next?.network_id === 'string') networkId.value = next.network_id;
    input.value = pretty(next);
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

function saveConfiguration() {
  let payload: unknown;
  try {
    payload = JSON.parse(input.value);
    if (!batch.value) payload = configuredRequest(payload);
  } catch (failure) {
    error.value = formatApiError(failure);
    return;
  }
  downloadBlob(new Blob([pretty(payload)], { type: 'application/json' }), `gazflow-${props.mode}.json`);
}

async function dispatch(draft: Draft): Promise<Report> {
  const request = draft.request;
  switch (draft.kind) {
    case 'steady': return apiV2.simulateSteady(request as SteadyRequest, lifetime.signal);
    case 'transient': return apiV2.simulateTransient(request as TransientRequest, lifetime.signal);
    case 'nova': return apiV2.validateNomination(request as NovaRequest, lifetime.signal);
    case 'calibration': return apiV2.calibrate(request as CalibrationRequest, lifetime.signal);
    case 'contingency': return apiV2.simulateContingency(request as ContingencyRequest, lifetime.signal);
    case 'comparison': return apiV2.compareNominations(request as ComparisonRequest, lifetime.signal);
    case 'capacity': return apiV2.estimateCapacity(request as CapacityRequest, lifetime.signal);
    default: throw new Error(`Étude inconnue ${draft.kind}`);
  }
}

async function run() {
  if (busy.value || !maySubmit.value) return;
  busy.value = true;
  results.value = [];
  error.value = '';
  try {
    const parsed = JSON.parse(input.value);
    let requests: Draft[];
    if (batch.value) {
      if (!Array.isArray(parsed) || !parsed.length) throw new Error('Une liste d’études est requise.');
      requests = parsed;
    } else {
      requests = [{ kind: props.mode, request: configuredRequest(parsed) }];
    }
    if (requests.some(draft => !permitted(draft.kind))) throw new Error('Le lot contient un calcul réservé à un autre rôle.');
    for (const draft of requests) {
      if (lifetime.signal.aborted) break;
      try {
        results.value.push({ kind: draft.kind, result: await dispatch(draft) });
      } catch (failure) {
        if (!lifetime.signal.aborted) results.value.push({ kind: draft.kind, reason: formatApiError(failure) });
      }
    }
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
}

onMounted(async () => {
  try {
    catalog.value = await apiV2.listNetworks(lifetime.signal);
    networkId.value ??= catalog.value.networks.find(item => item.recommended_demo)?.id ?? networkIds.value[0];
    if (!input.value.trim()) reset();
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  }
});
onUnmounted(() => lifetime.abort());
</script>

<style scoped>
pre { max-height: 28rem; max-width: 84vw; overflow: auto; }
</style>
