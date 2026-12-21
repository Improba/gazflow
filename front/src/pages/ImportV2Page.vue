<template>
  <q-page padding class="gf-page">
    <div class="gf-heading">
      <div>
        <h1>Importer un réseau</h1>
        <p>Choisissez le format de vos données, vérifiez les hypothèses, puis ouvrez le réseau sur la carte ou dans une étude.</p>
      </div>
    </div>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-tabs v-model="format" align="left" active-color="blue-3">
        <q-tab name="gaslib" label="GasLib" no-caps :disable="busy"/>
        <q-tab name="cartography" label="Cartographie" no-caps :disable="busy"/>
        <q-tab name="tables" label="Tables CSV" no-caps :disable="busy"/>
      </q-tabs>
      <q-form @submit="submit">
        <q-card-section v-if="format === 'gaslib'" class="row q-col-gutter-md">
          <q-file :model-value="net" accept=".net,.xml" label="Topologie .net" dark outlined class="col-12 col-sm-6"
            :disable="busy" @update:model-value="file => loadNet(file as File | null)" />
          <q-input v-model.number="atmosphere" label="Pression atmosphérique" suffix="Pa abs"
            type="number" step="any" min="0" dark outlined class="col-12 col-sm-6" :disable="busy" />
          <q-file v-model="cs" accept=".cs,.xml" label="Catalogue de machines .cs" dark outlined
            class="col-12 col-sm-6" clearable />
          <q-file v-model="scn" accept=".scn,.xml" label="Nomination .scn" dark outlined
            class="col-12 col-sm-6" clearable />
          <q-input v-model.number="density" label="Densité normale commune facultative" suffix="kg/m³"
            type="number" step="any" min="0" dark outlined class="col-12 col-sm-6" :disable="busy" />
          <div v-if="preview?.rows.length" class="col-12 q-gutter-y-md">
            <h2 class="text-h6 q-mb-xs">Minima d’entrée à vérifier</h2>
            <p class="text-caption">Le fichier déclare 0 bar. Vérifiez la source de chaque minimum. À 0 barg, la borne absolue vaut la pression atmosphérique saisie.</p>
            <p class="text-caption">Topologie SHA-256 {{ preview.fingerprint }}</p>
            <div class="row q-gutter-x-sm items-center">
              <q-file :model-value="null" accept=".json,application/json" label="Ouvrir une revue des minima" dark outlined
                :disable="busy" @update:model-value="file => loadPressureReview(file as File | null)" />
              <q-btn flat no-caps icon="download" label="Exporter la revue des minima" :disable="!pressureReview || busy" @click="exportPressureReview" />
            </div>
            <div v-for="row in preview.rows" :key="row.object" class="q-pa-sm rounded-borders bg-grey-10">
              <strong>{{ row.object }}</strong> · {{ row.from }} → {{ row.to }} · pressureInMin {{ row.original }} bar
              <div class="row q-col-gutter-sm q-mt-xs">
                <q-select v-model="row.kind" :options="pressureOptions" emit-value map-options dense dark outlined
                  :disable="busy" :label="`Décision pour ${row.object}`" class="col-12 col-md-4" />
                <q-input v-if="row.kind === 'corrected_absolute'" v-model.number="row.minimum" suffix="Pa abs"
                  :disable="busy" :label="`Minimum confirmé pour ${row.object}`" type="number" step="any" :min="atmosphere"
                  dense dark outlined class="col-12 col-md-4" />
                <q-input v-model="row.source" :label="`Source pour ${row.object}`" dense dark outlined maxlength="512"
                  :disable="busy" class="col-12 col-md-4" />
              </div>
              <div v-if="row.kind === 'zero_gauge'" class="text-caption q-mt-xs">Borne appliquée {{ atmosphere }} Pa abs</div>
            </div>
          </div>
        </q-card-section>
        <q-card-section v-else-if="format === 'tables'">
          <q-file v-model="files" multiple accept=".csv,.json" label="Fichiers CSV du réseau et de son cas" dark outlined
            use-chips clearable :disable="busy" />
          <p class="text-caption q-mt-sm q-mb-none">Décompressez le ZIP et sélectionnez ensemble manifest.csv, nodes.csv et les tables associées.
            Les unités figurent dans les en-têtes. Joignez aussi inlet_pressure_review.json, si présent,
            pour conserver l’origine des pressions minimales.</p>
        </q-card-section>
        <q-card-section v-else class="row q-col-gutter-md">
          <q-file v-model="nodes" accept=".geojson,.json,.csv,.zip" label="Couche nœuds" dark outlined
            class="col-12 col-sm-6" />
          <q-file v-model="edges" accept=".geojson,.json,.csv,.zip" label="Couche ouvrages" dark outlined
            class="col-12 col-sm-6" />
          <q-file v-model="mapping" accept=".json,application/json" label="Mapping des colonnes et des unités (JSON)"
            dark outlined class="col-12" />
          <p class="col-12 text-caption">Pour un shapefile, fournir une archive ZIP avec ses fichiers associés pour chaque couche.</p>
        </q-card-section>
        <q-card-actions>
          <q-btn type="submit" color="primary" icon="upload" label="Importer" :loading="busy" :disable="!canImport" />
        </q-card-actions>
        <q-card-section v-if="!canEditStudies" class="text-caption text-grey-4">
          L’import sur le serveur est réservé aux rôles Édition et Administration.
        </q-card-section>
      </q-form>
    </q-card>
    <q-card v-if="receipt" flat bordered class="bg-dark text-grey-2" aria-live="polite">
      <q-card-section>
        <div class="text-h6">{{ receipt.document.network_id }}</div>
        <div>{{ receipt.document.network.nodes.length }} nœuds · {{ receipt.document.network.edges.length }} ouvrages</div>
        <div v-if="receipt.nomination_ids.length">
          Nominations {{ receipt.nomination_ids.join(', ') }}
          <p class="text-caption">Le ZIP Tables décrit le réseau. Conservez les fichiers .scn séparément pour les nominations.</p>
        </div>
        <div class="text-caption">Révision {{ receipt.document.network_sha256 }}</div>
        <details v-if="receipt.table_report">
          <summary>{{ receipt.table_report.files.length }} tables · {{ receipt.table_report.assumptions.length }} hypothèses à vérifier</summary>
          <p v-for="note in receipt.table_report.notes" :key="note">{{ note }}</p>
          <ul><li v-for="(item, index) in receipt.table_report.assumptions" :key="index">
            {{ item.file }} · {{ item.column }} · lignes {{ item.lines.join(', ') }} · {{ item.meaning }}
          </li></ul>
        </details>
        <PressureDeclaration :applied="receipt.applied" />
        <details v-if="appliedValues.length">
          <summary>Valeurs appliquées</summary>
          <ul><li v-for="(item, index) in appliedValues" :key="index">
            {{ item.object }} · {{ item.field }} · {{ item.source }} · {{ item.value }}
          </li></ul>
        </details>
      </q-card-section>
      <q-card-actions>
        <q-btn flat label="Exporter les tables CSV" icon="download" :loading="exporting" @click="exportTables" />
        <q-btn flat label="Voir le réseau" icon="map" :to="{ name: 'map', query: { network: receipt.document.network_id } }" />
        <q-btn flat label="Ouvrir une étude" icon="science" :to="{ name: 'dashboard', query: { network: receipt.document.network_id } }" />
      </q-card-actions>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { useStudyNetwork } from 'src/composables/studyNetwork';
import { computed, ref } from 'vue';
import { canEditStudies } from 'src/services/access';
import { apiV2, type ImportReceipt, type NetworkImport } from 'src/services/apiV2';
import PressureDeclaration from 'src/components/workspace/PressureDeclaration.vue';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';
import { inspectGasLibNet, makePressureReview, restorePressureReview, type PressureReviewPreview } from 'src/utils/gasLibInletReview';

const format = ref<NetworkImport['format']>('gaslib');
const files = ref<File[] | null>(null);
const exporting = ref(false);
const net = ref<File>();
const cs = ref<File>();
const scn = ref<File>();
const atmosphere = ref(101325);
const density = ref<number | '' | null>(null);
const preview = ref<PressureReviewPreview>();
const inspecting = ref(false);
const pressureReview = computed(() => makePressureReview(preview.value, atmosphere.value));
const pressureOptions = [
  { label: 'Confirmer 0 barg', value: 'zero_gauge' },
  { label: 'Renseigner un minimum absolu confirmé', value: 'corrected_absolute' },
];
const nodes = ref<File>();
const edges = ref<File>();
const mapping = ref<File>();
const { remember } = useStudyNetwork();
const receipt = ref<ImportReceipt>();
const appliedValues = computed(() => receipt.value?.applied.filter(item => item.source !== 'external_declaration') ?? []);
const error = ref('');
const busy = ref(false);
const canImport = computed(() => canEditStudies.value && (format.value === 'gaslib'
  ? !!net.value && !inspecting.value && !!preview.value && Number.isFinite(atmosphere.value) && atmosphere.value > 0
    && (density.value == null || density.value === '' || (Number.isFinite(density.value) && density.value > 0))
    && (!preview.value.rows.length || !!pressureReview.value)
  : format.value === 'tables' ? !!files.value?.length : !!(nodes.value && edges.value && mapping.value)));

async function loadNet(file: File | null) {
  net.value = file ?? undefined;
  preview.value = undefined;
  receipt.value = undefined;
  error.value = '';
  inspecting.value = !!file;
  if (!file) return;
  try {
    const result = await inspectGasLibNet(file);
    if (net.value === file) preview.value = result;
  } catch (failure) {
    if (net.value === file) error.value = formatApiError(failure);
  } finally { if (net.value === file) inspecting.value = false; }
}

async function loadPressureReview(file: File | null) {
  const current = preview.value;
  if (!file || !current) return;
  error.value = '';
  try {
    const restored = restorePressureReview(current, JSON.parse(await file.text()) as unknown);
    if (preview.value === current) {
      preview.value = restored.preview;
      atmosphere.value = restored.atmosphere;
    }
  } catch (failure) { if (preview.value === current) error.value = formatApiError(failure); }
}

function exportPressureReview() {
  if (!pressureReview.value) return;
  downloadBlob(new Blob([JSON.stringify(pressureReview.value, null, 2)], { type: 'application/json' }), 'revue-minima-gaslib.json');
}

async function exportTables() {
  const snapshot = receipt.value;
  if (!snapshot || exporting.value) return;
  exporting.value = true;
  error.value = '';
  try {
    const { network_id, network_sha256 } = snapshot.document;
    const blob = await apiV2.exportTables(network_id, {
      base_sha256: network_sha256, conditions: snapshot.conditions,
    });
    downloadBlob(blob, 'gazflow-tables.zip');
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    exporting.value = false;
  }
}

async function submit() {
  if (!canImport.value || busy.value) return;
  busy.value = true;
  error.value = '';
  receipt.value = undefined;
  try {
    let request: NetworkImport;
    if (format.value === 'gaslib' && net.value) {
      request = {
        format: 'gaslib', net: net.value, cs: cs.value ?? undefined, scn: scn.value ?? undefined,
        atmosphere_pa_abs: atmosphere.value,
        flow_densities: typeof density.value === 'number' ? { common_kg_m3: density.value } : undefined,
        inlet_pressure_review: pressureReview.value,
      };
    } else if (format.value === 'tables' && files.value) {
      request = { format: 'tables', files: files.value };
    } else if (nodes.value && edges.value && mapping.value) {
      request = {
        format: 'cartography', nodes: nodes.value, edges: edges.value,
        mapping: JSON.parse(await mapping.value.text()),
      };
    } else {
      return;
    }
    receipt.value = await apiV2.importNetwork(request);
    remember(receipt.value.document.network_id);
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
}
</script>
