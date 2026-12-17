<template>
  <q-page padding class="gf-page">
    <div class="gf-heading">
      <div>
        <h1>Carte et révisions</h1>
        <p>Examinez les ouvrages et les résultats sur le réseau. Le schéma reste disponible sans coordonnées géographiques.</p>
      </div>
    </div>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-card-section class="row q-col-gutter-md items-center">
        <q-select :model-value="networkId" :options="networkIds" label="Réseau" dark outlined
          class="col-12 col-sm-6" :disable="busy" @update:model-value="selectNetwork" />
        <q-btn flat label="Importer" icon="upload_file" :to="{ name: 'import' }" />
        <q-btn flat :label="canEditStudies || canValidateNominations ? 'Lancer une étude' : 'Ouvrir les études'"
          icon="science" :disable="!document || !networkId || busy" :to="{ name: 'dashboard', query: { network: networkId } }" />
        <q-btn flat label="Exporter les tables CSV" icon="download" :disable="!document || busy"
          :loading="exportingTables" @click="exportTables" />
      </q-card-section>
      <q-form @submit="loadRun">
        <q-card-section class="row q-col-gutter-md items-center">
          <q-input v-model.trim="runId" label="Exécution à afficher" dark outlined class="col"
            :disable="busy" />
          <q-btn type="submit" flat label="Charger le résultat" :disable="!runId || busy" />
        </q-card-section>
      </q-form>
      <q-card-section v-if="study" aria-live="polite">
        <div>{{ studyLabel(study.kind) }} sur {{ study.network_id }} · {{ statusLabel(study.result.status) }}</div>
        <p v-if="study.kind === 'transient'" class="q-mt-xs q-mb-none text-cyan-3">
          {{ lastPublished }}
        </p>
        <div class="text-caption">Calcul {{ study.result.run_id }} · {{ study.result.model_stamp.eos_evaluation }}</div>
        <div v-if="geometryError" role="status" class="text-caption">
          {{ geometryError }}
        </div>
        <div v-else-if="document && !matchingRevision" role="status" class="text-caption">
          La topologie disponible correspond à une autre révision du réseau. Les mesures de l’archive sont accessibles dans l’onglet Résultats.
        </div>
      </q-card-section>
      <q-tabs v-if="document || study" v-model="section" align="left" active-color="blue-3">
        <q-tab v-if="document" name="map" label="Carte" no-caps :disable="!canMap" />
        <q-tab v-if="document" name="schema" label="Schéma" no-caps />
        <q-tab name="results" label="Résultats" no-caps />
        <q-tab v-if="document" name="edit" :label="canEditStudies ? 'Éditer' : 'Révisions'" no-caps />
      </q-tabs>
      <q-tab-panels v-if="document || study" v-model="section" class="bg-dark">
        <q-tab-panel v-if="canMap" name="map">
          <div class="map-frame">
            <CesiumViewer v-if="scene.nodes.length" :fetch-when-empty="false" />
          </div>
        </q-tab-panel>
        <q-tab-panel v-if="document" name="schema">
          <p v-if="!canMap" role="status" class="text-caption">
            Les coordonnées géographiques sont incomplètes. Le schéma montre les connexions entre les nœuds.
          </p>
          <SchematicView :selected-node-id="selectedNode" @select-node="selectedNode = $event" />
          <div v-if="selectedNode" class="q-mt-sm">
            {{ selectedNode }}<template v-if="selectedPressure != null">
              · {{ pressureLabel(selectedPressure) }} bar abs
            </template>
          </div>
        </q-tab-panel>
        <q-tab-panel name="results">
          <HydraulicResultsV2 v-if="result" :pressure="result.pressure" :temperature="result.temperature" :quality="result.quality"
            :mass-flow="result.mass" :normal-flow="result.normal" :outlet="result.outlet"
            :reference="result.reference"
            :energy="result.energy" :modes="result.modes" :stations="result.stations" />
          <div v-else>Aucune donnée hydraulique vérifiée pour cette exécution.</div>
        </q-tab-panel>
        <q-tab-panel v-if="document" name="edit" class="q-pa-none" />
      </q-tab-panels>
      <q-card-section v-if="document && editorNetworkId === document.network_id" v-show="section === 'edit'">
        <NetworkRevisionEditor :document="document" :busy="busy" @dirty="hasDraft = $event"
          @save="saveRevision" @reload="reloadNetwork" />
      </q-card-section>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { useStudyNetwork } from 'src/composables/studyNetwork';
import axios from 'axios';
import { Dialog } from 'quasar';
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { onBeforeRouteLeave, useRoute } from 'vue-router';
import CesiumViewer from 'src/components/CesiumViewer.vue';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import NetworkRevisionEditor from 'src/components/workspace/NetworkRevisionEditor.vue';
import SchematicView from 'src/components/workspace/SchematicView.vue';
import { canEditStudies, canValidateNominations } from 'src/services/access';
import { apiV2, type NetworkCatalog, type NetworkDocument, type SavedExportView } from 'src/services/apiV2';
import { useNetworkStore } from 'src/stores/network';
import { useSimulateStore } from 'src/stores/simulate';
import { formatApiError } from 'src/utils/importError';
import { statusLabel, studyLabel } from 'src/utils/studyLabels';
import { elapsed } from 'src/utils/transientComparison';
import { downloadBlob } from 'src/utils/downloadBlob';

type StudyArchive = Extract<SavedExportView, { schema_version: 'gazflow-export/v2' }>;
const { choose, remember } = useStudyNetwork();
const route = useRoute();
const scene = useNetworkStore();
const simulation = useSimulateStore();
const catalog = ref<NetworkCatalog>();
const networkId = ref<string>();
const document = ref<NetworkDocument>();
const hasDraft = ref(false);
const runId = ref('');
const archive = ref<StudyArchive>();
const replay = ref<StudyArchive>();
const error = ref('');
const geometryError = ref('');
const busy = ref(false);
const exportingTables = ref(false);
const canMap = computed(() => {
  const nodes = document.value?.network.nodes;
  return !!nodes?.length && nodes.every(({ coordinates }) =>
    Number.isFinite(coordinates?.longitude_deg) && Number.isFinite(coordinates?.latitude_deg));
});
const requestedTab = ref(route.name === 'workspace' ? 'schema' : 'map');
const section = computed({
  get: () => requestedTab.value === 'map' && !canMap.value ? 'schema' : requestedTab.value,
  set: (value: string) => { requestedTab.value = value; },
});
const editorNetworkId = ref<string>();
watch([section, () => document.value?.network_id], ([tab, id]) => {
  if (tab === 'edit') editorNetworkId.value = id;
  else if (editorNetworkId.value !== id) editorNetworkId.value = undefined;
});
const selectedNode = ref<string>();
const pressureFormat = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });
const lifetime = new AbortController();
const networkIds = computed(() => catalog.value?.networks.map(item => item.id) ?? []);
const study = computed(() => archive.value);
const rendered = computed(() => replay.value ?? archive.value);
const lastPublished = computed(() => {
  const item = rendered.value;
  if (item?.kind !== 'transient') return '';
  const step = item.result.accepted_steps.at(-1);
  if (!step) return 'Aucune sortie publiée pour ce calcul.';
  const origin = item.result.calendar_origin?.start_utc;
  const time = new Date(Date.parse(origin ?? '') + step.time_s * 1000);
  const stamp = Number.isFinite(time.getTime()) ? ' · ' + time.toISOString().replace('T', ' ').replace(/(\.000)?Z$/, ' UTC') : '';
  const horizon = item.result.summary?.requested_end_s;
  const incomplete = horizon != null && step.time_s < horizon ? ' · avant la fin demandée' : '';
  return 'Dernière sortie publiée à ' + elapsed(step.time_s) + stamp + incomplete;
});
const result = computed(() => {
  const study = rendered.value;
  if (study?.kind === 'steady' && study.result.status === 'converged') {
    const values = study.result.values;
    return {
      pressure: values.pressure_pa_abs, mass: values.mass_flow_kg_s, normal: values.normal_flow_m3_s,
      temperature: values.temperature_k, energy: values.energy_flow_w, quality: values.quality?.node_properties,
      modes: values.element_modes, stations: values.compressor_stations,
      outlet: false, reference: study.result.model_stamp.model_options.reference_conditions,
    };
  }
  if (study?.kind === 'transient') {
    const step = study.result.accepted_steps.at(-1);
    if (step) return {
      pressure: step.pressure_pa_abs, mass: step.outlet_mass_flow_kg_s, normal: step.outlet_normal_flow_m3_s,
      temperature: step.temperature_k, energy: step.outlet_energy_flow_w, quality: step.quality?.node_properties,
      modes: step.element_modes, stations: step.compressor_stations,
      outlet: true, reference: study.result.model_stamp.model_options.reference_conditions,
    };
  }
  return undefined;
});
const matchingRevision = computed(() => document.value != null &&
  rendered.value?.network_id === document.value.network_id &&
  rendered.value.result.model_stamp.network_sha256 === document.value.network_sha256);
const selectedPressure = computed(() => matchingRevision.value && selectedNode.value
  ? result.value?.pressure[selectedNode.value] : undefined);

function pressureLabel(pressurePa: number): string {
  return pressureFormat.format(pressurePa / 1e5);
}

function applyNetwork(next: NetworkDocument) {
  selectedNode.value = undefined;
  document.value = next;
  networkId.value = next.network_id;
  scene.activeNetwork = next.network_id;
  scene.nodes = next.network.nodes.map(node => ({
    id: node.id, x: node.coordinates?.longitude_deg ?? Number.NaN, y: node.coordinates?.latitude_deg ?? Number.NaN,
    lon: node.coordinates?.longitude_deg ?? null, lat: node.coordinates?.latitude_deg ?? null,
    height_m: node.elevation_m, pressure_fixed_bar: null, flow_min_m3s: null, flow_max_m3s: null,
  }));
  scene.pipes = next.network.edges.map(edge => ({
    id: edge.id, from: edge.from, to: edge.to, kind: edge.kind,
    length_km: edge.kind === 'pipe' ? edge.length_m / 1e3 : 0,
    diameter_mm: edge.kind === 'pipe' ? edge.diameter_m * 1e3 : 0,
  }));
}

watch([result, matchingRevision], ([values, matching]) => {
  simulation.result = values && matching ? {
    pressures: Object.fromEntries(Object.entries(values.pressure).map(([id, pressure]) => [id, pressure / 1e5])),
    flows: values.normal,
    iterations: 0,
    residual: 0,
    converged: true,
  } : null;
}, { immediate: true });

async function selectNetwork(id: string) {
  if (!id || id === networkId.value || !(await confirmDiscard())) return;
  archive.value = undefined;
  replay.value = undefined;
  geometryError.value = '';
  await execute(async () => {
    applyNetwork(await apiV2.readNetwork(id, lifetime.signal));
    remember(id);
  });
}

async function execute(work: () => Promise<void>) {
  busy.value = true;
  error.value = '';
  try {
    await work();
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
}

async function loadRun() {
  if (!runId.value || busy.value || !(await confirmDiscard())) return;
  await execute(async () => {
    const next = await apiV2.readRun(runId.value, lifetime.signal);
    if (next.result.run_id !== runId.value) throw new Error('Ce résultat ne correspond pas au calcul demandé.');
    const requestedSection = requestedTab.value;
    archive.value = next;
    replay.value = undefined;
    document.value = undefined;
    hasDraft.value = false;
    selectedNode.value = undefined;
    networkId.value = next.network_id;
    geometryError.value = '';
    section.value = 'results';

    try {
      applyNetwork(await apiV2.readNetwork(next.network_id, lifetime.signal));
    } catch (failure) {
      if (lifetime.signal.aborted) return;
      geometryError.value = axios.isAxiosError(failure) && failure.response?.status === 404
        ? `Le réseau ${next.network_id} n’est plus disponible dans le catalogue. La géométrie de l’archive ne peut pas être affichée.`
        : `Impossible de charger la topologie du réseau. ${formatApiError(failure)}`;
    }

    if (next.kind === 'nova' && next.result.outcome.verdict === 'feasible') {
      const expected = next.result.outcome.replay_run_id;
      const item = await apiV2.readRun(expected, lifetime.signal);
      if (item.kind !== 'steady' || item.result.run_id !== expected || item.network_id !== next.network_id ||
          item.result.model_stamp.network_sha256 !== next.result.model_stamp.network_sha256) {
        throw new Error('Ce rejeu hydraulique ne correspond pas au calcul demandé.');
      }
      replay.value = item;
    }
    if (matchingRevision.value) section.value = requestedSection;
  });
}

async function saveRevision(network: NetworkDocument['network']) {
  const base = document.value;
  if (!canEditStudies.value || !base || busy.value) return;
  await execute(async () => {
    applyNetwork(await apiV2.replaceNetwork(base.network_id, { base_sha256: base.network_sha256, network }));
  });
}

async function exportTables() {
  const base = document.value;
  if (!base || exportingTables.value) return;
  exportingTables.value = true;
  error.value = '';
  try {
    const blob = await apiV2.exportTables(base.network_id, { base_sha256: base.network_sha256 });
    if (!lifetime.signal.aborted) downloadBlob(blob, 'gazflow-tables.zip');
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  } finally { exportingTables.value = false; }
}

function confirmDiscard(): Promise<boolean> {
  if (!hasDraft.value) return Promise.resolve(true);
  return new Promise(resolve => {
    Dialog.create({
      title: 'Quitter le brouillon ?',
      message: 'Les modifications non enregistrées de ce réseau seront perdues.',
      ok: { label: 'Quitter le brouillon', color: 'primary' },
      cancel: { label: 'Revenir au brouillon', flat: true },
      dark: true,
    }).onOk(() => resolve(true)).onDismiss(() => resolve(false));
  });
}

async function reloadNetwork() {
  const id = networkId.value;
  if (!id || busy.value || !(await confirmDiscard())) return;
  await execute(async () => applyNetwork(await apiV2.readNetwork(id, lifetime.signal)));
}

onBeforeRouteLeave(confirmDiscard);

onMounted(async () => {
  const requestedRun = typeof route.query.run === 'string' ? route.query.run : undefined;
  if (requestedRun) {
    runId.value = requestedRun;
    await loadRun();
  }
  await execute(async () => {
    catalog.value = await apiV2.listNetworks(lifetime.signal);
    if (archive.value) return;
    if (requestedRun) return;
    const id = choose(catalog.value.networks);
    if (id) {
      applyNetwork(await apiV2.readNetwork(id, lifetime.signal));
      remember(id);
    }
  });
});

onUnmounted(() => {
  lifetime.abort();
  simulation.result = null;
});
</script>

<style scoped>
.map-frame { height: min(60vh, 44rem); min-height: 22rem; position: relative; }
</style>
