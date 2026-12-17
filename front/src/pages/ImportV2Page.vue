<template>
  <q-page padding class="q-gutter-md">
    <h1 class="text-h5 q-mb-none">Importer un réseau</h1>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-tabs v-model="format" align="left" active-color="blue-3">
        <q-tab name="gaslib" label="GasLib" no-caps :disable="busy"/>
        <q-tab name="cartography" label="Cartographie" no-caps :disable="busy"/>
        <q-tab name="tables" label="Tables CSV" no-caps :disable="busy"/>
      </q-tabs>
      <q-form @submit="submit">
        <q-card-section v-if="format === 'gaslib'" class="row q-col-gutter-md">
          <q-file v-model="net" accept=".net,.xml" label="Topologie .net" dark outlined class="col-12 col-sm-6" />
          <q-input v-model.number="atmosphere" label="Pression atmosphérique" suffix="Pa abs"
            type="number" step="any" min="0" dark outlined class="col-12 col-sm-6" />
          <q-file v-model="cs" accept=".cs,.xml" label="Catalogue de machines .cs" dark outlined
            class="col-12 col-sm-6" clearable />
          <q-file v-model="scn" accept=".scn,.xml" label="Nomination .scn" dark outlined
            class="col-12 col-sm-6" clearable />
        </q-card-section>
        <q-card-section v-else-if="format === 'tables'">
          <q-file v-model="files" multiple accept=".csv" label="Fichiers CSV du réseau et de son cas" dark outlined
            use-chips clearable :disable="busy" />
          <p class="text-caption q-mt-sm q-mb-none">Sélectionnez ensemble manifest.csv, nodes.csv et les tables associées. Les unités figurent dans les en-têtes.</p>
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
        <div v-if="receipt.nomination_ids.length">Nominations {{ receipt.nomination_ids.join(', ') }}</div>
        <div class="text-caption">Révision {{ receipt.document.network_sha256 }}</div>
        <details v-if="receipt.table_report">
          <summary>{{ receipt.table_report.files.length }} tables · {{ receipt.table_report.assumptions.length }} hypothèses à vérifier</summary>
          <p v-for="note in receipt.table_report.notes" :key="note">{{ note }}</p>
          <ul><li v-for="(item, index) in receipt.table_report.assumptions" :key="index">
            {{ item.file }} · {{ item.column }} · lignes {{ item.lines.join(', ') }} · {{ item.meaning }}
          </li></ul>
        </details>
        <details v-if="receipt.applied.length">
          <summary>Valeurs appliquées</summary>
          <ul><li v-for="(item, index) in receipt.applied" :key="index">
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
import { computed, ref } from 'vue';
import { canEditStudies } from 'src/services/access';
import { apiV2, type ImportReceipt, type NetworkImport } from 'src/services/apiV2';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';

const format = ref<NetworkImport['format']>('gaslib');
const files = ref<File[] | null>(null);
const exporting = ref(false);
const net = ref<File>();
const cs = ref<File>();
const scn = ref<File>();
const atmosphere = ref(101325);
const nodes = ref<File>();
const edges = ref<File>();
const mapping = ref<File>();
const receipt = ref<ImportReceipt>();
const error = ref('');
const busy = ref(false);
const canImport = computed(() => canEditStudies.value && (format.value === 'gaslib'
  ? !!net.value && Number.isFinite(atmosphere.value) && atmosphere.value > 0
  : format.value === 'tables' ? !!files.value?.length : !!(nodes.value && edges.value && mapping.value)));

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
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
}
</script>
