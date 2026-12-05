<template>
  <q-page padding class="q-gutter-md">
    <h1 class="text-h5 q-mb-none">{{ route.name === 'workspace' ? 'Espace d’étude' : 'Carte du réseau' }}</h1>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-card-section class="row q-col-gutter-md items-center">
        <q-select v-model="networkId" :options="networkIds" label="Réseau" dark outlined
          class="col-12 col-sm-6" :disable="busy" @update:model-value="selectNetwork" />
        <q-btn flat label="Importer" icon="upload_file" :to="{ name: 'import' }" />
        <q-btn flat label="Lancer une étude" icon="science" :to="{ name: 'dashboard', query: { network: networkId } }" />
      </q-card-section>
      <q-form @submit="loadRun">
        <q-card-section class="row q-col-gutter-md items-center">
          <q-input v-model.trim="runId" label="Exécution à afficher" dark outlined class="col"
            :disable="busy" />
          <q-btn type="submit" flat label="Charger le résultat" :disable="!runId || busy" />
        </q-card-section>
      </q-form>
      <q-card-section v-if="study" aria-live="polite">
        <div>{{ study.kind }} · {{ study.result.status }}</div>
        <div class="text-caption">Calcul {{ study.result.run_id }} · {{ study.result.model_stamp.eos_evaluation }}</div>
        <div v-if="!matchingRevision" class="text-caption">
          Les résultats proviennent d’une révision différente de la topologie affichée.
        </div>
      </q-card-section>
      <q-tabs v-if="document" v-model="section" align="left" active-color="blue-3">
        <q-tab name="map" label="Carte" no-caps />
        <q-tab name="schema" label="Schéma" no-caps />
        <q-tab name="results" label="Résultats" no-caps />
        <q-tab name="edit" label="Éditer" no-caps />
      </q-tabs>
      <q-tab-panels v-if="document" v-model="section" class="bg-dark">
        <q-tab-panel name="map">
          <div class="map-frame">
            <CesiumViewer v-if="scene.nodes.length" :fetch-when-empty="false" />
          </div>
        </q-tab-panel>
        <q-tab-panel name="schema">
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
        <q-tab-panel name="edit">
          <q-form @submit="saveRevision">
            <p class="text-caption">Révision {{ document.network_sha256 }}</p>
            <q-input v-model="revisionText" type="textarea" label="Topologie typée (JSON)"
              dark outlined :disable="busy" input-style="min-height: 16rem; font-family: monospace" />
            <q-btn type="submit" color="primary" label="Enregistrer la révision" class="q-mt-md"
              :disable="busy || !revisionText.trim()" />
          </q-form>
        </q-tab-panel>
      </q-tab-panels>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import CesiumViewer from 'src/components/CesiumViewer.vue';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import SchematicView from 'src/components/workspace/SchematicView.vue';
import { apiV2, type NetworkCatalog, type NetworkDocument, type SavedExportView } from 'src/services/apiV2';
import { useNetworkStore } from 'src/stores/network';
import { useSimulateStore } from 'src/stores/simulate';
import { formatApiError } from 'src/utils/importError';

type StudyArchive = Extract<SavedExportView, { schema_version: 'gazflow-export/v2' }>;
const route = useRoute();
const scene = useNetworkStore();
const simulation = useSimulateStore();
const catalog = ref<NetworkCatalog>();
const networkId = ref<string>();
const document = ref<NetworkDocument>();
const revisionText = ref('');
const runId = ref('');
const archive = ref<StudyArchive>();
const replay = ref<StudyArchive>();
const error = ref('');
const busy = ref(false);
const section = ref(route.name === 'workspace' ? 'schema' : 'map');
const selectedNode = ref<string>();
const pressureFormat = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });
const lifetime = new AbortController();
const networkIds = computed(() => catalog.value?.networks.map(item => item.id) ?? []);
const study = computed(() => archive.value);
const result = computed(() => {
  const rendered = replay.value ?? archive.value;
  if (rendered?.kind === 'steady' && rendered.result.status === 'converged') {
    const values = rendered.result.values;
    return {
      pressure: values.pressure_pa_abs, mass: values.mass_flow_kg_s, normal: values.normal_flow_m3_s,
      temperature: values.temperature_k, energy: values.energy_flow_w, quality: values.quality?.node_properties,
      modes: values.element_modes, stations: values.compressor_stations,
      outlet: false, reference: rendered.result.model_stamp.model_options.reference_conditions,
    };
  }
  if (rendered?.kind === 'transient') {
    const step = rendered.result.accepted_steps.at(-1);
    if (step) return {
      pressure: step.pressure_pa_abs, mass: step.outlet_mass_flow_kg_s, normal: step.outlet_normal_flow_m3_s,
      temperature: step.temperature_k, energy: step.outlet_energy_flow_w, quality: step.quality?.node_properties,
      modes: step.element_modes, stations: step.compressor_stations,
      outlet: true, reference: rendered.result.model_stamp.model_options.reference_conditions,
    };
  }
  return undefined;
});
const selectedPressure = computed(() => selectedNode.value ? result.value?.pressure[selectedNode.value] : undefined);
const matchingRevision = computed(() => (replay.value ?? archive.value)?.result.model_stamp.network_sha256 === document.value?.network_sha256);

function pressureLabel(pressurePa: number): string {
  return pressureFormat.format(pressurePa / 1e5);
}

function applyNetwork(next: NetworkDocument) {
  selectedNode.value = undefined;
  document.value = next;
  networkId.value = next.network_id;
  revisionText.value = JSON.stringify(next.network, null, 2);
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
  archive.value = undefined;
  replay.value = undefined;
  await execute(async () => applyNetwork(await apiV2.readNetwork(id, lifetime.signal)));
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
  if (!runId.value || busy.value) return;
  await execute(async () => {
    const next = await apiV2.readRun(runId.value, lifetime.signal);
    if (document.value?.network_id !== next.network_id) applyNetwork(await apiV2.readNetwork(next.network_id, lifetime.signal));
    archive.value = next;
    replay.value = next.kind === 'nova' && next.result.outcome.verdict === 'feasible'
      ? await apiV2.readRun(next.result.outcome.replay_run_id, lifetime.signal) : undefined;
  });
}

async function saveRevision() {
  const base = document.value;
  if (!base || busy.value) return;
  await execute(async () => {
    const network = JSON.parse(revisionText.value) as NetworkDocument['network'];
    applyNetwork(await apiV2.replaceNetwork(base.network_id, { base_sha256: base.network_sha256, network }));
  });
}

onMounted(async () => {
  await execute(async () => {
    catalog.value = await apiV2.listNetworks(lifetime.signal);
    const requested = typeof route.query.network === 'string' ? route.query.network : undefined;
    const id = requested ?? catalog.value.networks.find(item => item.recommended_demo)?.id ?? networkIds.value[0];
    if (id) applyNetwork(await apiV2.readNetwork(id, lifetime.signal));
  });
  if (typeof route.query.run === 'string') {
    runId.value = route.query.run;
    await loadRun();
  }
});

onUnmounted(() => {
  lifetime.abort();
  simulation.result = null;
});
</script>

<style scoped>
.map-frame { height: min(60vh, 44rem); min-height: 22rem; position: relative; }
</style>
