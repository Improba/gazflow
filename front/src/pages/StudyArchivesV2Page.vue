<template>
  <q-page padding class="q-gutter-md">
    <h1 class="text-h5 q-mb-none">Archives d’étude</h1>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-form @submit="loadRun">
        <q-card-section class="row q-col-gutter-md items-center">
          <q-input v-model.trim="runId" label="Identifiant d’exécution" class="col" dark outlined :disable="busy" />
          <q-btn type="submit" color="primary" label="Ouvrir" :disable="!runId || busy" />
        </q-card-section>
      </q-form>
      <q-card-section>
        <q-file v-model="file" accept=".json,application/json" label="Lire un fichier JSON GazFlow"
          dark outlined :disable="busy" @update:model-value="readFile" />
      </q-card-section>
    </q-card>
    <q-card v-if="recent.length" flat bordered class="bg-dark text-grey-2">
      <q-list dark separator>
        <q-item v-for="entry in recent" :key="entry.run_id" clickable
          @click="runId = entry.run_id; loadRun()">
          <q-item-section>
            <q-item-label>{{ entry.kind }} · {{ entry.status }} · {{ entry.network_id }}</q-item-label>
            <q-item-label caption>{{ entry.run_id }} · modèle {{ entry.model_version }}</q-item-label>
          </q-item-section>
        </q-item>
      </q-list>
    </q-card>
    <q-card v-if="archive" flat bordered class="bg-dark text-grey-2">
      <q-card-section v-if="'compatibility' in archive" aria-live="polite">
        <div class="text-h6">{{ archive.compatibility }}</div>
        <details><summary>Données originales</summary><pre>{{ pretty(archive.original) }}</pre></details>
        <q-btn v-if="file" flat icon="download" label="Enregistrer le fichier original" @click="saveOriginal" />
      </q-card-section>
      <template v-else>
        <q-card-section aria-live="polite">
          <div class="text-h6">{{ archive.kind }} · {{ archive.result.status }}</div>
          <div>{{ archive.network_id }} · {{ archive.result.run_id }}</div>
          <div class="text-caption">Modèle {{ archive.result.model_stamp.version }} · {{ archive.result.model_stamp.eos_evaluation }}</div>
          <div class="text-caption">Pression en Pa absolus · débit en kg/s et m³/s aux références de l’estampille</div>
          <details><summary>Rapport et estampille</summary><pre>{{ pretty(archive) }}</pre></details>
        </q-card-section>
        <q-card-section v-if="review" class="q-pt-none">
          <h2 class="text-subtitle1 q-my-sm">Validation du résultat archivé</h2>
          <div class="text-caption digest">SHA-256 · {{ review.revision_sha256 }}</div>
          <p v-if="review.approval" role="status" class="text-green-3">
            Version approuvée par {{ review.approval.actor }} le {{ review.approval.approved_at_utc }}
            · Journal n° {{ review.approval.audit_id }}
          </p>
          <template v-else-if="canApproveRuns">
            <q-checkbox v-model="examined" dark :disable="busy"
              label="J’ai examiné le rapport et les limites de cette version." />
            <q-btn no-caps outline color="cyan-3" label="Approuver cette version"
              :disable="busy || !examined" @click="approve" />
          </template>
          <p v-else class="text-grey-4">En attente de validation.</p>
        </q-card-section>
        <q-card-actions>
          <q-btn flat label="Enregistrer le JSON" icon="download" @click="save" />
          <q-btn v-if="isServerRun" flat label="Exporter les résultats ZIP" icon="archive"
            @click="downloadZip(archive.result.run_id)" />
          <q-btn v-if="isServerRun && archive.kind === 'transient'"
            flat label="Comparer les résultats transitoires" icon="compare_arrows"
            :to="{ name: 'transient', query: { run: archive.result.run_id } }" />
          <q-btn v-if="isServerRun && ['steady', 'nova', 'transient'].includes(archive.kind)"
            flat label="Voir sur la carte" icon="map" :to="{ name: 'map', query: { run: archive.result.run_id } }" />
        </q-card-actions>
      </template>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { useRoute } from 'vue-router';
import { canApproveRuns, identity } from 'src/services/access';
import { apiV2, type RunReview, type RunSummary, type SavedExportView } from 'src/services/apiV2';
import { formatApiError } from 'src/utils/importError';
import { downloadBlob } from 'src/utils/downloadBlob';

const route = useRoute();
const runId = ref('');
const recent = ref<RunSummary[]>([]);
const file = ref<File>();
const archive = ref<SavedExportView>();
const error = ref('');
const busy = ref(false);
const isServerRun = ref(false);
const review = ref<RunReview>();
const examined = ref(false);

async function approve() {
  const inspected = review.value;
  if (!canApproveRuns.value || !inspected || !examined.value || busy.value || inspected.approval) return;
  busy.value = true;
  error.value = '';
  try {
    const receipt = await apiV2.approveRun(inspected);
    if (receipt.run_id !== inspected.run_id || receipt.revision_sha256 !== inspected.revision_sha256 || !receipt.approval) {
      throw new Error('La confirmation reçue ne correspond pas à la version examinée.');
    }
    review.value = receipt;
  } catch (failure) {
    review.value = undefined;
    error.value = formatApiError(failure) + ' Rouvre le résultat pour vérifier son état.';
  } finally {
    examined.value = false;
    busy.value = false;
  }
}

function pretty(value: unknown): string {
  return JSON.stringify(value, null, 2);
}

async function view(read: () => Promise<SavedExportView>, server: boolean) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  review.value = undefined;
  examined.value = false;
  archive.value = undefined;
  try {
    archive.value = await read();
    isServerRun.value = server;
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
}

async function loadRun() {
  const id = runId.value;
  if (!id || busy.value) return;
  await view(async () => {
    if (!identity.value?.protected) return apiV2.readRun(id);
    const item = await apiV2.readReviewedRun(id);
    review.value = item.review;
    return item.archive;
  }, true);
}

async function readFile(selected: File | null) {
  if (selected) await view(async () => apiV2.readSavedExport(await selected.text()), false);
}

function saveOriginal() {
  if (file.value) downloadBlob(file.value, file.value.name);
}

function save() {
  if (!archive.value || 'compatibility' in archive.value) return;
  downloadBlob(new Blob([pretty(archive.value)], { type: 'application/json' }), `${archive.value.result.run_id}.json`);
}

async function downloadZip(id: string) {
  try {
    downloadBlob(await apiV2.downloadRun(id, 'zip'), `${id}.zip`);
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

onMounted(async () => {
  if (typeof route.query.run === 'string') {
    runId.value = route.query.run;
    await loadRun();
  }
  try { recent.value = await apiV2.listRuns(); } catch (failure) { error.value ||= formatApiError(failure); }
});
</script>

<style scoped>
.digest { overflow-wrap: anywhere; }
pre { max-height: 34rem; overflow: auto; }
</style>
