<template>
  <q-page padding class="gf-page">
    <div class="gf-heading">
      <div>
        <h1>Archives d’étude</h1>
        <p>Retrouvez un calcul et consultez son résultat avant de le transmettre ou de le valider.</p>
      </div>
    </div>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <div class="archives-layout">
      <q-card dark flat bordered class="recent-studies">
        <q-card-section>
          <h2 class="text-h6 q-my-none">Études récentes</h2>
          <q-input v-if="recent.length" v-model="search" label="Rechercher dans les études récentes"
            hint="Type de calcul, réseau, état ou fragment d’identifiant" type="search" dark outlined dense clearable
            class="q-mt-sm" />
          <p v-if="listing" role="status" class="text-grey-4 q-mb-none">Chargement des études récentes…</p>
          <p v-else-if="listError" role="status" class="text-amber-3 q-mb-none">{{ listError }}</p>
          <p v-else-if="!recent.length" class="text-grey-4 q-mb-none">Aucune étude archivée {{ savedPlace }}.</p>
          <p v-else-if="!matchingStudies.length" role="status" class="text-grey-4 q-mb-none">
            Aucune étude récente ne correspond à la recherche.
          </p>
        </q-card-section>
        <q-list v-if="matchingStudies.length" dark separator class="recent-list" role="group" aria-label="Études récentes">
          <q-item v-for="entry in matchingStudies" :key="entry.run_id" tag="button" type="button"
            class="study-row full-width" role="button" clickable :disable="busy" :active="entry.run_id === selectedId"
            :aria-pressed="entry.run_id === selectedId" @click="loadRun(entry.run_id)">
            <q-item-section>
              <q-item-label>{{ studyLabel(entry.kind) }}</q-item-label>
              <q-item-label caption>{{ entry.network_id }}</q-item-label>
              <q-item-label caption><code>{{ compactStudyId(entry.run_id) }}</code></q-item-label>
            </q-item-section>
            <q-item-section side top>
              <q-badge outline :color="statusColor(entry.status)" :label="statusLabel(entry.status)" />
            </q-item-section>
          </q-item>
        </q-list>
      </q-card>

      <q-card dark flat bordered class="selected-study" :aria-busy="busy">
        <q-card-section v-if="!archive">
          <h2 ref="selectionHeading" tabindex="-1" class="text-h6 q-my-none">Étude sélectionnée</h2>
          <p class="text-grey-4 q-mb-none" role="status">
            {{ busy ? 'Ouverture de l’étude…' : 'Sélectionner une étude récente ou ouvrir un résultat.' }}
          </p>
        </q-card-section>
        <q-card-section v-else-if="'pair40' in archive" aria-live="polite">
          <h2 ref="selectionHeading" tabindex="-1" class="text-h6 q-my-none">GasLib-40 · Comparaison de deux conduites</h2>
          <Pair40Outcome :report="archive.pair40" />
          <q-btn v-if="file" flat icon="download" label="Enregistrer le fichier original" @click="saveOriginal" />
        </q-card-section>
        <q-card-section v-else-if="'hydrates' in archive">
          <h2 ref="selectionHeading" tabindex="-1" class="text-h6 q-my-none">Eau libre et hydrates · R23</h2>
          <HydratesProfileOutcome :report="archive.hydrates" />
          <q-btn v-if="file" flat icon="download" label="Enregistrer le fichier original" @click="saveOriginal" />
        </q-card-section>
        <q-card-section v-else-if="'compatibility' in archive" aria-live="polite">
          <h2 ref="selectionHeading" tabindex="-1" class="text-h6 q-my-none">{{ archive.compatibility }}</h2>
          <p v-if="file" class="text-grey-4 q-mb-sm">{{ file.name }}</p>
          <details><summary>Données originales</summary><pre>{{ pretty(archive.original) }}</pre></details>
          <q-btn v-if="file" flat icon="download" label="Enregistrer le fichier original" @click="saveOriginal" />
        </q-card-section>
        <template v-else>
          <q-card-section aria-live="polite">
            <h2 ref="selectionHeading" tabindex="-1" class="text-h6 q-my-none">{{ studyLabel(archive.kind) }}</h2>
            <dl class="study-identifiers">
              <dt>Réseau</dt><dd>{{ archive.network_id }}</dd>
              <dt>Exécution</dt>
              <dd>
                <details v-if="compactStudyId(archive.result.run_id) !== archive.result.run_id" class="execution-id">
                  <summary><code>{{ compactStudyId(archive.result.run_id) }}</code> <span>Identifiant complet</span></summary>
                  <code>{{ archive.result.run_id }}</code>
                </details>
                <code v-else>{{ archive.result.run_id }}</code>
              </dd>
              <dt v-if="!isServerRun && file">Fichier</dt><dd v-if="!isServerRun && file">{{ file.name }}</dd>
            </dl>
            <div class="row items-center q-gutter-sm">
              <span>État du calcul</span>
              <q-badge outline :color="statusColor(archive.result.status)" :label="statusLabel(archive.result.status)" />
            </div>
            <p v-if="stateDetail" class="q-mt-sm q-mb-none"
              :class="{ 'text-amber-3': statusColor(archive.result.status) === 'amber-3' }">{{ stateDetail }}</p>
            <StudyOutcome :kind="archive.kind === 'n_minus_one' ? 'contingency' : archive.kind" :result="archive.result" />
            <details class="q-mt-md">
              <summary>Rapport et estampille</summary>
              <p class="text-caption q-my-sm">
                Modèle {{ archive.result.model_stamp.version }} · {{ archive.result.model_stamp.eos_evaluation }}.
                Pression en Pa absolus · débit en kg/s et m³/s aux références de l’estampille.
              </p>
              <pre>{{ archiveReport }}</pre>
            </details>
          </q-card-section>
          <q-separator v-if="review" dark />
          <q-card-section v-if="review">
            <h3 class="text-subtitle1 q-my-none">Validation du résultat archivé</h3>
            <div class="text-caption digest">SHA-256 · {{ review.revision_sha256 }}</div>
            <p v-if="review.approval" role="status" class="text-green-3 q-mt-sm q-mb-none">
              Version approuvée par {{ review.approval.actor }} le {{ review.approval.approved_at_utc }}
              · Journal n° {{ review.approval.audit_id }}
            </p>
            <template v-else>
              <p class="text-grey-4 q-mt-sm q-mb-none">En attente de validation.</p>
              <template v-if="canApproveRuns">
                <q-checkbox v-model="examined" dark :disable="busy"
                  label="J’ai examiné le rapport et les limites de cette version." />
                <q-btn no-caps outline color="primary" label="Approuver cette version"
                  :disable="busy || !examined" @click="approve" />
              </template>
            </template>
          </q-card-section>
          <q-card-actions>
            <q-btn flat label="Enregistrer le JSON" icon="download" @click="save" />
            <q-btn v-if="isServerRun" flat label="Exporter les résultats ZIP" icon="archive"
              @click="downloadZip(archive.result.run_id)" />
            <q-btn v-if="isServerRun && ['steady', 'nova'].includes(archive.kind)"
              flat label="Examiner les pressions" icon="insights"
              :to="{ name: 'dashboard', query: { run: archive.result.run_id } }" />
            <q-btn v-if="isServerRun && archive.kind === 'transient'"
              flat label="Analyser le calcul transitoire" icon="timeline"
              :to="{ name: 'transient', query: { run: archive.result.run_id } }" />
            <q-btn v-if="isServerRun && ['steady', 'nova', 'transient'].includes(archive.kind)"
              flat label="Voir sur la carte" icon="map" :to="{ name: 'map', query: { run: archive.result.run_id } }" />
          </q-card-actions>
        </template>
      </q-card>

      <q-card dark flat bordered class="open-study">
        <q-card-section>
          <h2 class="text-h6 q-my-none">Ouvrir par identifiant ou fichier</h2>
          <q-form class="lookup-form q-mt-sm" @submit="loadRun(runId)">
            <q-input v-model.trim="runId" label="Identifiant d’exécution" hint="Collez l’identifiant complet."
              dark outlined dense :disable="busy" />
            <q-btn type="submit" color="primary" label="Ouvrir" :disable="!runId || busy" />
          </q-form>
          <q-file v-model="file" accept=".json,application/json" label="Lire un fichier JSON GazFlow"
            hint="Résultat archivé, comparaison GasLib-40 ou profil d’hydrates R23."
            dark outlined dense :disable="busy" class="q-mt-md" @update:model-value="readFile" />
        </q-card-section>
      </q-card>
    </div>
  </q-page>
</template>

<script setup lang="ts">
import { explainProof } from 'src/utils/nominationReview';
import { computed, nextTick, onMounted, onUnmounted, ref, shallowRef, watch } from 'vue';
import { compactStudyId, filterArchiveStudies } from 'src/utils/archiveSearch';
import { statusLabel, studyLabel } from 'src/utils/studyLabels';
import { readPair40Review, type Pair40Review } from 'src/utils/pair40Review';
import { readHydratesProfile, type HydratesProfile } from 'src/utils/hydratesProfile';
import HydratesProfileOutcome from 'src/components/HydratesProfileOutcome.vue';
import Pair40Outcome from 'src/components/Pair40Outcome.vue';
import StudyOutcome from 'src/components/StudyOutcome.vue';
import { useRoute } from 'vue-router';
import { canApproveRuns, identity } from 'src/services/access';
import { apiV2, type RunReview, type RunSummary, type SavedExportView } from 'src/services/apiV2';
import { formatApiError } from 'src/utils/importError';
import { downloadBlob } from 'src/utils/downloadBlob';
import { savedPlace } from 'src/services/desktop';

const route = useRoute();
const session = identity.value;
const lifetime = new AbortController();
const runId = ref('');
const search = ref<string | null>(null);
const recent = ref<RunSummary[]>([]);
const listing = ref(true);
const listError = ref('');
const file = ref<File | null>(null);
type ArchiveView = SavedExportView | { pair40: Pair40Review } | { hydrates: HydratesProfile };
const archive = shallowRef<ArchiveView>();
const selectionHeading = ref<HTMLElement>();
const error = ref('');
const busy = ref(false);
const isServerRun = ref(false);
const review = ref<RunReview>();
const examined = ref(false);

function statusColor(status: string): string {
  switch (status) {
    case 'converged': return 'primary';
    case 'not_converged':
    case 'ill_posed': return 'amber-3';
    default: return 'grey-4';
  }
}

const matchingStudies = computed(() => filterArchiveStudies(recent.value, search.value ?? ''));

const selectedId = computed(() => {
  const item = archive.value;
  return isServerRun.value && item && 'result' in item ? item.result.run_id : undefined;
});
const archiveReport = computed(() => archive.value ? pretty(archive.value) : '');

const stateDetail = computed(() => {
  const item = archive.value;
  if (!item || !('result' in item)) return '';
  if ('reason' in item.result && item.result.reason) return item.result.reason;
  if (item.kind === 'nova') {
    const outcome = item.result.outcome;
    switch (outcome.verdict) {
      case 'feasible': return 'Nomination vérifiée par un rejeu hydraulique.';
      case 'infeasible': return `Infaisabilité démontrée. ${explainProof(outcome)}`;
      case 'not_found': return 'Faisabilité indéterminée. Aucun point vérifié pendant cette recherche.';
    }
  }
  return '';
});

function sessionActive() {
  return !!session && identity.value === session && !lifetime.signal.aborted;
}

async function approve() {
  const inspected = review.value;
  if (!sessionActive() || !canApproveRuns.value || !inspected || !examined.value ||
      busy.value || inspected.approval || inspected.run_id !== selectedId.value) return;
  busy.value = true;
  error.value = '';
  try {
    const receipt = await apiV2.approveRun(inspected);
    if (!sessionActive()) return;
    if (receipt.run_id !== inspected.run_id || receipt.revision_sha256 !== inspected.revision_sha256 || !receipt.approval) {
      throw new Error('La confirmation reçue ne correspond pas à la version examinée.');
    }
    review.value = receipt;
  } catch (failure) {
    if (sessionActive()) {
      review.value = undefined;
      error.value = formatApiError(failure) + ' Rouvre le résultat pour vérifier son état.';
    }
  } finally {
    examined.value = false;
    busy.value = false;
  }
}

function pretty(value: unknown): string {
  return JSON.stringify(value, null, 2);
}

async function view(read: () => Promise<{ archive: ArchiveView; review?: RunReview }>, server: boolean, focus: boolean) {
  if (!sessionActive() || busy.value) return;
  busy.value = true;
  error.value = '';
  review.value = undefined;
  examined.value = false;
  archive.value = undefined;
  isServerRun.value = false;
  try {
    const opened = await read();
    if (!sessionActive()) return;
    archive.value = opened.archive;
    review.value = opened.review;
    isServerRun.value = server;
  } catch (failure) {
    if (sessionActive()) error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
  if (focus && archive.value) {
    const opened = archive.value;
    await nextTick();
    if (sessionActive() && archive.value === opened) selectionHeading.value?.focus();
  }
}

async function loadRun(id: string, focus = true) {
  if (!id || !sessionActive() || busy.value) return;
  file.value = null;
  await view(async () => {
    if (session?.protected) return apiV2.readReviewedRun(id);
    const opened = await apiV2.readRun(id, lifetime.signal);
    if (opened.result.run_id !== id) throw new Error('Le résultat reçu ne correspond pas à l’identifiant demandé.');
    return { archive: opened };
  }, true, focus);
}

async function readFile(selected: File | null) {
  if (!selected) return;
  await view(async () => {
    const content = await selected.text();
    if (!sessionActive()) throw new Error('La session a pris fin.');
    const hydrates = readHydratesProfile(content);
    if (hydrates) return { archive: { hydrates } };
    const pair40 = readPair40Review(content);
    if (pair40) return { archive: { pair40 } };
    return { archive: await apiV2.readSavedExport(content) };
  }, false, true);
}

function saveOriginal() {
  if (sessionActive() && file.value) downloadBlob(file.value, file.value.name);
}

function save() {
  if (!sessionActive() || !archive.value || !('result' in archive.value)) return;
  downloadBlob(new Blob([archiveReport.value], { type: 'application/json' }), `${archive.value.result.run_id}.json`);
}

async function downloadZip(id: string) {
  if (!sessionActive()) return;
  try {
    const content = await apiV2.downloadRun(id, 'zip');
    if (sessionActive()) downloadBlob(content, `${id}.zip`);
  } catch (failure) {
    if (sessionActive()) error.value = formatApiError(failure);
  }
}

onMounted(async () => {
  if (!sessionActive()) return;
  try {
    const runs = await apiV2.listRuns(lifetime.signal);
    if (sessionActive()) recent.value = runs;
  } catch (failure) {
    if (sessionActive()) listError.value = formatApiError(failure);
  } finally {
    if (sessionActive()) listing.value = false;
  }
});

let handledLink: string | undefined;
watch([() => route.query.run, busy], ([requested, working]) => {
  if (route.name !== 'exports') return;
  if (typeof requested !== 'string' || !requested) {
    handledLink = undefined;
    return;
  }
  if (working || requested === handledLink) return;
  handledLink = requested;
  void loadRun(requested, false);
}, { immediate: true });

onUnmounted(() => lifetime.abort());
</script>

<style scoped>
.archives-layout {
  display: grid;
  grid-template-columns: minmax(0, 5fr) minmax(0, 6fr);
  grid-template-rows: auto 1fr;
  grid-template-areas: 'recent selected' 'open selected';
  gap: 1rem;
  align-items: start;
  margin-top: 1rem;
}
.recent-studies { grid-area: recent; }
.selected-study { grid-area: selected; }
.open-study { grid-area: open; }
.recent-list { max-height: 31rem; overflow-y: auto; }
.study-row {
  text-align: start;
  background: transparent;
  color: inherit;
  border: 0;
  border-inline-start: .2rem solid transparent;
}
.study-row[aria-pressed='true'] {
  border-inline-start-color: #53d8c6;
  background: rgba(83, 216, 198, .1);
}
.study-row code {
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.digest { overflow-wrap: anywhere; }
.execution-id summary { cursor: pointer; }
.execution-id summary span { color: #b6c4d2; }
.lookup-form {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: .5rem;
  align-items: start;
}
.study-identifiers {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: .2rem .75rem;
  margin: .75rem 0;
  overflow-wrap: anywhere;
}
.study-identifiers dd { margin: 0; }
.study-identifiers dt { color: #b6c4d2; }
pre { max-height: 34rem; overflow: auto; }
@media (max-width: 760px) {
  .archives-layout {
    grid-template-columns: minmax(0, 1fr);
    grid-template-rows: auto;
    grid-template-areas: 'recent' 'selected' 'open';
  }
  .recent-list { max-height: 17rem; }
}
</style>
