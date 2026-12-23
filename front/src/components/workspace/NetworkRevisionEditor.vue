<template>
  <div class="revision-editor">
    <div class="editor-heading">
      <div>
        <h2 class="text-h6 q-my-none">Brouillon du réseau</h2>
        <p class="text-caption text-blue-grey-3 q-mb-none">
          {{ document.network_id }} · Révision {{ savedRevision }} <code :title="document.network_sha256">{{ shortHash(document.network_sha256) }}</code>
          <span v-if="dirty"> · Modifications à enregistrer</span>
        </p>
      </div>
      <div class="row q-gutter-sm">
        <q-btn flat no-caps icon="undo" label="Annuler la dernière action" :disable="busy || !undoStack.length" @click="undo" />
        <q-btn flat no-caps icon="refresh" :label="isDesktop ? 'Relire la révision enregistrée' : 'Relire le serveur'" :disable="busy" @click="emit('reload')" />
        <q-btn unelevated no-caps color="primary" icon="save" label="Enregistrer la révision" :loading="busy"
          :disable="!canEditStudies || !dirty || blockingIssues" @click="save" />
      </div>
    </div>
    <p v-if="!canEditStudies" class="text-caption text-blue-grey-3 q-mb-none">
      Le brouillon et les diagnostics sont accessibles dans cet onglet. L’enregistrement sur le serveur est réservé aux rôles Édition et Administration.
    </p>

    <q-banner v-if="error" dense class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <p v-if="notice" class="text-caption text-teal-3 q-mb-none" role="status">{{ notice }}</p>

    <div class="editor-tools">
      <q-btn-toggle v-model="view" :options="views" dark outline no-caps :disable="busy" aria-label="Vue d’édition" />
      <q-btn outline no-caps color="cyan-3" icon="add_location" label="Ajouter un nœud" :disable="busy" @click="beginNode" />
      <q-btn outline no-caps color="cyan-3" icon="add_link" label="Ajouter un ouvrage" :disable="busy || draft.nodes.length < 2"
        @click="beginEdge()" />
      <q-btn v-if="adding" flat no-caps label="Fermer la création" :disable="busy" @click="cancelCreation" />
      <q-toggle v-if="adding === 'node' || placing" :model-value="placing" label="Placer sur la vue géographique"
        dark dense :disable="busy" @update:model-value="togglePlacement" />
    </div>

    <div class="editor-tools">
      <div class="row items-center q-gutter-sm">
        <span class="text-caption text-blue-grey-3">Couches</span>
        <q-checkbox v-model="layers.nodes" dark dense label="Nœuds" />
        <q-checkbox v-model="layers.pipes" dark dense label="Conduites" />
        <q-checkbox v-model="layers.equipment" dark dense label="Ouvrages" />
      </div>
      <q-select v-model="targetKey" :options="objects" label="Sélectionner un objet" emit-value map-options clearable
        class="search-object" dark dense outlined :disable="busy || !objects.length" />
      <q-select v-model="pressureUnit" :options="pressureUnits" label="Unité de pression"
        dark dense outlined :disable="busy" />
    </div>
    <p v-if="placing" class="text-caption text-blue-grey-3 q-mb-none" role="status">
      Cliquer dans la vue géographique. La longitude et la latitude sont aussi modifiables dans l’inspecteur.
    </p>
    <p v-else-if="adding === 'edge'" class="text-caption text-blue-grey-3 q-mb-none" role="status">
      Choisir deux nœuds sur le graphe ou dans l’inspecteur, de l’amont vers l’aval.
    </p>

    <NetworkDraftGraph :network="draft" :geographic="view === 'geographic'" :placing="placing"
      :selected="selected" :references="references" :layers="layers" @select="selectGraphic" @place="place" />

    <NetworkObjectInspector :network="draft" :target="selected" :adding="adding"
      :reference-nodes="references" :pressure-unit="pressureUnit" :suggested-from="suggestedFrom"
      :suggested-to="suggestedTo" :placed="placed" :disabled="busy"
      @node="node => commitNode(node)" @edge="edge => commitEdge(edge)" @remove="remove"
      @place-node="togglePlacement(true)" @toggle-reference="toggleReference"
      @connect-from="beginEdge" @split="openSplit" />

    <q-form v-if="separating" class="split-form" @submit="separate">
      <h3 class="text-subtitle1 q-my-none">Séparer {{ separating }}</h3>
      <p class="text-caption text-blue-grey-3">
        La section amont garde son identifiant. Les deux sections reprennent le diamètre, la rugosité et les limites de la conduite.
      </p>
      <div class="editor-tools">
        <q-input v-model="splitForm.nodeId" label="Identifiant du nœud de séparation" dark dense outlined :disable="busy" />
        <q-input v-model="splitForm.edgeId" label="Identifiant de la section aval" dark dense outlined :disable="busy" />
        <q-input v-model.number="splitForm.percent" type="number" step="any" label="Position depuis l’amont" suffix="%"
          dark dense outlined :disable="busy" />
        <q-btn type="submit" color="primary" label="Appliquer la séparation" no-caps :disable="busy" />
        <q-btn flat label="Fermer" no-caps :disable="busy" @click="separating = undefined" />
      </div>
    </q-form>

    <q-card flat bordered class="bg-dark">
      <q-card-section>
        <h3 class="text-subtitle1 q-my-none">Diagnostic du brouillon</h3>
        <p class="text-caption text-blue-grey-3 q-mb-xs">
          Les entrées proposent des références de pression pour ce contrôle. La pression de l’étude se définit dans le calcul.
        </p>
        <p v-if="!issues.length" class="text-teal-3 q-mb-none" role="status">Réseau connexe avec référence de pression choisie.</p>
        <q-list v-else dense separator aria-label="Diagnostics du réseau">
          <q-item v-for="(issue, i) in issues" :key="i" :clickable="!!issue.target"
            @click="issue.target && select(issue.target)">
            <q-item-section avatar>
              <q-icon :name="issue.blocking ? 'error_outline' : 'warning_amber'"
                :color="issue.blocking ? 'red-3' : 'amber-3'" />
            </q-item-section>
            <q-item-section>
              <q-item-label>{{ issue.message }}</q-item-label>
              <q-item-label v-if="issue.target" caption>{{ issue.target.id }}</q-item-label>
            </q-item-section>
          </q-item>
        </q-list>
      </q-card-section>
    </q-card>

    <q-card flat bordered class="bg-dark">
      <q-card-section>
        <h3 class="text-subtitle1 q-my-none">Révisions</h3>
        <p class="text-caption text-blue-grey-3 q-mb-sm">
          {{ identity?.protected ? 'Historique serveur et copies temporaires de cette session.'
            : isDesktop ? 'Révisions enregistrées et copies de travail récentes de ce poste.'
              : 'Historique serveur et copies locales récentes de ce navigateur.' }}
          Une révision rouverte devient un brouillon à enregistrer.
        </p>
        <p v-if="storageWarning" class="text-caption text-amber-3 q-mb-sm" role="status">{{ storageWarning }}</p>
        <p v-if="historyError" class="text-caption text-amber-3 q-mb-sm" role="status">{{ historyError }}</p>
        <div class="editor-tools">
          <q-select v-model="comparisonKey" :options="revisionOptions" label="Comparer le brouillon à" emit-value map-options
            class="search-object" dense dark outlined :disable="busy" />
          <q-btn v-if="comparisonDocument" outline no-caps color="cyan-3" icon="restore"
            label="Rouvrir cette révision" :disable="busy" @click="restore" />
          <q-btn v-if="serverHistory?.next_before_revision_id != null" flat no-caps color="cyan-3"
            :label="isDesktop ? 'Révisions plus anciennes' : 'Révisions serveur plus anciennes'" :disable="busy" :loading="historyLoading" @click="older" />
        </div>
        <p v-if="revisionLoading" class="text-caption q-mb-none q-mt-sm" role="status">Lecture de la révision {{ savedRevision }}…</p>
        <p v-else-if="revisionError" class="text-caption text-amber-3 q-mb-none q-mt-sm" role="status">{{ revisionError }}</p>
        <p v-else-if="!changes.length" class="text-caption q-mb-none q-mt-sm">Aucun écart avec la révision sélectionnée.</p>
        <q-markup-table v-else flat dense dark bordered class="q-mt-sm">
          <thead><tr><th scope="col">Objet</th><th scope="col">Écart</th><th scope="col">Attributs modifiés</th></tr></thead>
          <tbody>
            <tr v-for="change in changes" :key="change.key">
              <td>{{ change.type }} · {{ change.id }}</td>
              <td>{{ change.change }}</td>
              <td>{{ change.fields.join(', ') }}</td>
            </tr>
          </tbody>
        </q-markup-table>
        <q-expansion-item v-if="serverView?.import_metadata" dense dark
          label="Métadonnées de l’import sélectionné" icon="description" class="q-mt-sm">
          <div class="text-caption">{{ serverView.import_metadata.format }}
            <template v-if="serverView.import_metadata.nomination_ids.length">
              · Nominations {{ serverView.import_metadata.nomination_ids.join(', ') }}</template>
          </div>
          <PressureDeclaration :applied="serverView.import_metadata.applied" />
          <pre class="import-metadata">{{ JSON.stringify(serverView.import_metadata, null, 2) }}</pre>
        </q-expansion-item>
      </q-card-section>
    </q-card>

    <q-expansion-item dense label="Attributs avancés du brouillon (JSON)" icon="code" dark>
      <q-input v-model="advanced" type="textarea" label="Topologie typée" :disable="busy" input-style="min-height: 12rem; font-family: monospace"
        dark outlined class="q-mt-sm" />
      <q-btn flat no-caps color="cyan-3" label="Appliquer le JSON au brouillon" :disable="busy" class="q-mt-sm" @click="applyAdvanced" />
    </q-expansion-item>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref, shallowRef, watch } from 'vue';
import { canEditStudies, identity, studyStorage } from 'src/services/access';
import { isDesktop } from 'src/services/desktop';
import { apiV2, type NetworkDocument, type NetworkRevisionHistory, type NetworkRevisionView } from 'src/services/apiV2';
import PressureDeclaration from './PressureDeclaration.vue';
import NetworkDraftGraph from './NetworkDraftGraph.vue';
import NetworkObjectInspector from './NetworkObjectInspector.vue';
import {
  cloneNetwork, compareRevisions, diagnoseNetwork, edgeLabel, nextId, parseDraft, putEdge,
  putNode, removeTarget, splitPipe, type Coordinates, type Network, type NetworkEdge, type NetworkNode, type Target,
} from 'src/utils/networkRevision';
import { loadRevisions, recordRevision, type SavedRevision } from 'src/utils/networkRevisionHistory';

const props = defineProps<{ document: NetworkDocument; busy: boolean }>();
const emit = defineEmits<{ save: [network: Network]; reload: []; dirty: [value: boolean] }>();

const savedRevision = isDesktop ? 'enregistrée' : 'serveur';
const draft = shallowRef(cloneNetwork(props.document.network));
const undoStack = shallowRef<Network[]>([]);
const views = [{ value: 'schematic', label: 'Schéma' }, { value: 'geographic', label: 'Coordonnées' }];
const view = ref('schematic');
const pressureUnits = ['Pa abs', 'bar abs'] as const;
const pressureUnit = ref<typeof pressureUnits[number]>('bar abs');
const layers = reactive({ nodes: true, pipes: true, equipment: true });
const selected = ref<Target>();
const adding = ref<'node' | 'edge'>();
const suggestedFrom = ref<string>();
const suggestedTo = ref<string>();
const placing = ref(false);
const placed = ref<Coordinates>();
const separating = ref<string>();
const splitForm = reactive({ nodeId: '', edgeId: '', percent: 50 as number | '' });
const references = ref<string[]>([]);
const notice = ref('');
const error = ref('');
const advanced = ref('');
const comparisonKey = ref<string>();
const storageWarning = ref('');
const revisions = shallowRef<SavedRevision[]>([]);
const serverHistory = shallowRef<NetworkRevisionHistory>();
const serverView = shallowRef<NetworkRevisionView>();
const historyError = ref('');
const revisionError = ref('');
const historyLoading = ref(false);
const revisionLoading = ref(false);
let historyRequest: AbortController | undefined;

const issues = computed(() => diagnoseNetwork(draft.value, references.value));
const blockingIssues = computed(() => issues.value.some(issue => issue.blocking));
const dirty = computed(() => compareRevisions(props.document.network, draft.value).length > 0);
function save() {
  if (canEditStudies.value && !props.busy && dirty.value && !blockingIssues.value) emit('save', draft.value);
}
const localRevisions = computed(() => revisions.value.filter(item => item.network_id === props.document.network_id));
const comparisonDocument = computed<NetworkDocument | undefined>(() => comparisonKey.value?.startsWith('server:')
  ? serverView.value?.document
  : localRevisions.value.find(item => `local:${item.network_sha256}` === comparisonKey.value));
const changes = computed(() => compareRevisions(comparisonDocument.value?.network ?? props.document.network, draft.value));
const shortHash = (hash: string) => hash.slice(0, 12);
const revisionOptions = computed(() => [
  { label: `Serveur · ${shortHash(props.document.network_sha256)}`, value: undefined },
  ...(serverHistory.value?.revisions ?? []).map(item => ({
    label: `Serveur r${item.revision_id} · ${shortHash(item.network_sha256)} · ${new Date(item.recorded_at_utc).toLocaleString('fr-FR')}`
      + (item.revision_id === serverHistory.value?.current_revision_id ? ' · courante' : ''),
    value: `server:${item.revision_id}`,
  })),
  ...localRevisions.value.filter(item => item.network_sha256 !== props.document.network_sha256).map(item => ({
    label: `${shortHash(item.network_sha256)} · ${new Date(item.observedAt).toLocaleString('fr-FR')}`,
    value: `local:${item.network_sha256}`,
  })),
]);
const targetCode = (target: Target) => `${target.type}:${target.id}`;
const objects = computed(() => [
  ...draft.value.nodes.map(node => ({ label: `Nœud ${node.id}`, value: targetCode({ type: 'node', id: node.id }) })),
  ...draft.value.edges.map(edge => ({ label: `${edgeLabel(edge.kind)} ${edge.id}`, value: targetCode({ type: 'edge', id: edge.id }) })),
]);
const targetKey = computed({
  get: () => selected.value ? targetCode(selected.value) : null,
  set: (key: string | null) => {
    if (key == null) { select(undefined); return; }
    select({ type: key.startsWith('node:') ? 'node' : 'edge', id: key.slice(5) });
  },
});

watch(() => props.document, (document, previous, onCleanup) => {
  draft.value = cloneNetwork(document.network);
  undoStack.value = [];
  advanced.value = JSON.stringify(draft.value, null, 2);
  references.value = document.network.nodes.filter(node => node.kind === 'entry').map(node => node.id);
  cancelCreation();
  selected.value = undefined;
  separating.value = undefined;
  error.value = '';
  notice.value = previous?.network_id === document.network_id && previous.network_sha256 !== document.network_sha256
    ? `Révision ${savedRevision} actualisée.` : '';
  try {
    const storage = studyStorage();
    if (previous?.network_id !== document.network_id) revisions.value = loadRevisions(storage);
    const saved = recordRevision(storage, revisions.value, document);
    revisions.value = saved.revisions;
    storageWarning.value = saved.retained ? '' : 'Cette révision dépasse la capacité de conservation locale ou le stockage est inaccessible.';
  } catch {
    storageWarning.value = 'Le stockage local du navigateur est inaccessible.';
  }
  comparisonKey.value = previous?.network_id === document.network_id
    && localRevisions.value.some(item => item.network_sha256 === previous.network_sha256)
    && previous.network_sha256 !== document.network_sha256 ? `local:${previous.network_sha256}` : undefined;
  historyRequest = new AbortController();
  const request = historyRequest;
  onCleanup(() => request.abort());
  serverHistory.value = undefined;
  void fetchHistory(request.signal);
}, { immediate: true });

watch(() => [props.document.network_id, comparisonKey.value] as const, async ([id, key], _, onCleanup) => {
  serverView.value = undefined;
  revisionError.value = '';
  revisionLoading.value = false;
  if (!key?.startsWith('server:')) return;
  const request = new AbortController();
  onCleanup(() => request.abort());
  revisionLoading.value = true;
  try {
    const view = await apiV2.readNetworkRevision(id, Number(key.slice(7)), request.signal);
    if (!request.signal.aborted) serverView.value = view;
  } catch {
    if (!request.signal.aborted) revisionError.value = `La révision ${savedRevision} sélectionnée est indisponible.`;
  } finally {
    if (!request.signal.aborted) revisionLoading.value = false;
  }
});

async function fetchHistory(signal: AbortSignal, before?: number) {
  historyLoading.value = true;
  historyError.value = '';
  try {
    const history = await apiV2.listNetworkRevisions(props.document.network_id, before, signal);
    if (signal.aborted) return;
    serverHistory.value = before && serverHistory.value
      ? { ...history, revisions: [...serverHistory.value.revisions, ...history.revisions] } : history;
  } catch {
    if (!signal.aborted) historyError.value = isDesktop ? 'Révisions enregistrées indisponibles. Les copies de travail restent accessibles.'
      : 'Historique serveur indisponible. Les copies locales restent accessibles.';
  } finally {
    if (!signal.aborted) historyLoading.value = false;
  }
}

function older() {
  const before = serverHistory.value?.next_before_revision_id;
  if (before != null && historyRequest && !historyLoading.value) void fetchHistory(historyRequest.signal, before);
}

watch(dirty, value => emit('dirty', value), { immediate: true });
watch(draft, next => {
  advanced.value = JSON.stringify(next, null, 2);
  if (selected.value && !objects.value.some(item => item.value === targetCode(selected.value!))) selected.value = undefined;
});

function perform(action: () => void) {
  error.value = '';
  notice.value = '';
  try { action(); } catch (failure) {
    error.value = failure instanceof Error ? failure.message : String(failure);
  }
}

function commit(network: Network) {
  if (!compareRevisions(draft.value, network).length) return;
  undoStack.value = [...undoStack.value.slice(-19), draft.value];
  draft.value = network;
}

function undo() {
  const prior = undoStack.value.at(-1);
  if (!prior) return;
  error.value = '';
  cancelCreation();
  separating.value = undefined;
  draft.value = prior;
  undoStack.value = undoStack.value.slice(0, -1);
  notice.value = 'Dernière modification du brouillon annulée.';
}

function cancelCreation() {
  adding.value = undefined;
  suggestedFrom.value = undefined;
  suggestedTo.value = undefined;
  placing.value = false;
  placed.value = undefined;
}

function select(target: Target | undefined) {
  if (props.busy) return;
  cancelCreation();
  separating.value = undefined;
  selected.value = target;
}

function selectGraphic(target: Target) {
  if (props.busy) return;
  if (adding.value === 'edge' && target.type === 'node') {
    if (!suggestedFrom.value || suggestedTo.value) {
      suggestedFrom.value = target.id;
      suggestedTo.value = undefined;
    } else if (target.id !== suggestedFrom.value) {
      suggestedTo.value = target.id;
    }
  } else {
    select(target);
  }
}

function beginNode() {
  select(undefined);
  adding.value = 'node';
  if (view.value === 'geographic') togglePlacement(true);
}

function beginEdge(from?: string) {
  select(undefined);
  suggestedFrom.value = from;
  adding.value = 'edge';
  layers.nodes = true;
}

function togglePlacement(enabled: boolean) {
  placing.value = enabled;
  if (enabled) view.value = 'geographic';
}

function place(coordinates: Coordinates) {
  if (!placing.value || props.busy) return;
  placed.value = coordinates;
  placing.value = false;
}

function commitNode(node: NetworkNode) {
  perform(() => {
    commit(putNode(draft.value, node));
    select({ type: 'node', id: node.id });
  });
}
function commitEdge(edge: NetworkEdge) {
  perform(() => {
    commit(putEdge(draft.value, edge));
    select({ type: 'edge', id: edge.id });
  });
}
function remove() {
  const target = selected.value;
  if (target) perform(() => {
    commit(removeTarget(draft.value, target));
    select(undefined);
  });
}
function toggleReference() {
  const id = selected.value?.id;
  if (id) references.value = references.value.includes(id)
    ? references.value.filter(item => item !== id) : [...references.value, id];
}
function openSplit(id: string) {
  separating.value = id;
  splitForm.nodeId = nextId(draft.value, 'N');
  splitForm.edgeId = nextId(draft.value, `${id}-aval`);
  splitForm.percent = 50;
}
function separate() {
  const id = separating.value;
  if (id) perform(() => {
    commit(splitPipe(draft.value, id, splitForm.nodeId, splitForm.edgeId, Number(splitForm.percent) / 100));
    select({ type: 'node', id: splitForm.nodeId });
  });
}

function restore() {
  const revision = comparisonDocument.value;
  if (!revision) return;
  select(undefined);
  commit(cloneNetwork(revision.network));
  notice.value = `Révision ${shortHash(revision.network_sha256)} rouverte dans le brouillon.`;
}

function applyAdvanced() {
  perform(() => {
    select(undefined);
    commit(parseDraft(advanced.value));
    notice.value = 'Attributs avancés appliqués au brouillon.';
  });
}
</script>

<style scoped>
.revision-editor { display: grid; gap: .9rem; }
.editor-heading, .editor-tools { display: flex; flex-wrap: wrap; gap: .6rem; align-items: center; }
.editor-heading { justify-content: space-between; }
.search-object { flex: 1 1 14rem; min-width: 10rem; }
.split-form { padding: .8rem; border: 1px solid #425767; border-radius: .6rem; }
.q-markup-table th, .q-markup-table td { text-align: left; white-space: normal; }
.import-metadata { max-height: 16rem; overflow: auto; }
</style>
