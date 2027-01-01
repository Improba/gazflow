<template>
  <q-page padding class="gf-page">
    <div class="gf-heading"><div><h1>{{ title }}</h1><p>{{ introduction }}</p></div></div>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-form @submit="run">
        <q-card-section class="row q-col-gutter-md">
          <q-select v-if="!batch" :model-value="networkId" :options="networkIds" label="Réseau" dark outlined
            class="col-12 col-sm-6" :class="{ 'col-md-4': guided }" :disable="busy || hasPendingNumbers" @update:model-value="selectNetwork" />
          <q-select v-if="guided && draftObject && typeof draftObject.preset === 'string'"
            :model-value="draftObject.preset" :options="presets" label="Composition du gaz" dark outlined emit-value map-options
            class="col-12 col-sm-6 col-md-4" :disable="busy" @update:model-value="value => setField(['preset'], value)" />
          <q-file v-model="inputFile" label="Ouvrir un fichier JSON" dark outlined
            accept=".json,application/json" class="col-12" :class="{ 'col-sm-6': !batch && !guided, 'col-md-4': guided }"
            :disable="busy || hasPendingNumbers" @update:model-value="loadFile" />
        </q-card-section>
        <q-tabs v-if="guided" v-model="tab" align="left" active-color="teal-3">
          <q-tab name="fields" label="Champs d’étude" no-caps :disable="busy" />
          <q-tab name="json" label="Configuration JSON" no-caps :disable="busy || hasPendingNumbers" />
        </q-tabs>
        <template v-if="guided && tab === 'fields'">
          <q-card-section v-if="!draftObject" class="text-grey-4">
            Ouvrez Configuration JSON pour corriger l’objet de l’étude.
          </q-card-section>
          <template v-else>
            <q-card-section v-for="form in nominationForms" :key="form.key" class="request-fields">
              <h2 class="text-subtitle1 q-mt-none q-mb-sm">{{ form.title }}</h2>
              <p v-if="isInlineNomination(draftObject[form.key])" class="text-caption q-mb-sm">
                Cette nomination est fournie dans la configuration JSON.
              </p>
              <p v-else-if="networkDocument && !nominations.length" class="text-caption q-mb-sm">
                Aucune nomination enregistrée. Fournissez ses données dans Configuration JSON.
              </p>
              <div class="row q-col-gutter-md">
                <q-select v-if="!isInlineNomination(draftObject[form.key])" :label="form.label" :options="nominations" :option-label="nominationLabel"
                  :model-value="fieldText([form.key, 'nomination_id'])" dark outlined class="col-12 col-md-4"
                  :disable="busy || !nominations.length" @update:model-value="value => setField([form.key, 'nomination_id'], value)" />
                <q-select :label="'Nœud nominé de référence' + form.suffix" :options="boundaryNodes" clearable
                  :model-value="fieldText([form.key, 'verification_pressure_node'])" dark outlined class="col-12 col-md-4"
                  :disable="busy || !networkDocument" @update:model-value="value => setField([form.key, 'verification_pressure_node'], value ?? undefined)" />
                <q-input :label="'Pression absolue initiale' + form.suffix" suffix="bar abs" hide-bottom-space type="number" step="any" min="0"
                  :model-value="numericText([form.key, 'verification_initial_pressure_pa_abs'])" dark outlined class="col-12 col-md-4" :disable="busy"
                  :error="Boolean(numericError([form.key, 'verification_initial_pressure_pa_abs']))"
                  :error-message="numericError([form.key, 'verification_initial_pressure_pa_abs'])"
                  @update:model-value="value => setNumber([form.key, 'verification_initial_pressure_pa_abs'], value, positive, true)" />
              </div>
            </q-card-section>
            <q-card-section v-if="mode === 'contingency'" class="request-fields">
              <h2 class="text-subtitle1 q-mt-none q-mb-sm">Indisponibilités et commandes</h2>
              <div class="row q-col-gutter-md">
                <q-select :model-value="draftObject.mode" :options="controlModes" emit-value map-options
                  label="Commandes après l’indisponibilité" dark outlined class="col-12 col-md-5" :disable="busy || hasPendingNumbers"
                  @update:model-value="selectControlMode" />
                <q-select :model-value="selectedOutages?.map(item => item.value) ?? []" :options="outageOptions"
                  label="Ouvrages indisponibles" multiple use-chips emit-value map-options dark outlined
                  class="col-12 col-md-7" :disable="busy || !networkDocument || !selectedOutages" @update:model-value="selectOutages" />
              </div>
              <p class="text-caption text-grey-4 q-mb-none">Chaque ouvrage sélectionné est étudié séparément. Le mode réajustable utilise NoVa avec IPOPT.</p>
              <template v-if="draftObject.mode === 'fixed_controls'">
                <div v-for="field in fixedFields" :key="field.key" class="row q-col-gutter-md items-start">
                  <q-select :model-value="fixedNodes[field.key]" :options="field.key === 'pressure_pa_abs' ? nodeIds : boundaryNodes"
                    :label="field.nodeLabel" dark outlined class="col-12 col-md-5" :disable="busy || !networkDocument"
                    @update:model-value="value => selectFixedNode(field.key, value)" />
                  <q-input :key="fixedNodes[field.key] ?? ''" :model-value="numericText(fixedPath(field.key))" hide-bottom-space type="number" step="any"
                    :label="field.label" :suffix="field.unit" dark outlined class="col-12 col-md-5"
                    :disable="busy || !fixedNodes[field.key]" :error="Boolean(numericError(fixedPath(field.key)))"
                    :error-message="numericError(fixedPath(field.key))"
                    @update:model-value="value => setNumber(fixedPath(field.key), value, field.key === 'pressure_pa_abs' ? positive : finite, true)" />
                  <span class="col-12 col-md-2 text-caption text-grey-4">{{ countFixed(field.key) }} nœud(s) renseigné(s)</span>
                </div>
                <p class="text-caption text-grey-4 q-mb-none">Un débit négatif représente un soutirage. Les consignes de vannes, régulateurs et stations sont accessibles dans Configuration JSON.</p>
              </template>
            </q-card-section>
            <q-card-section v-if="mode === 'capacity'" class="request-fields">
              <h2 class="text-subtitle1 q-mt-none q-mb-sm">Sortie et plage d’étude</h2>
              <div class="row q-col-gutter-md">
                <q-select :model-value="fieldText(['exit_id'])" :options="exitNodes" label="Sortie à étudier" dark outlined
                  class="col-12 col-sm-6" :disable="busy || !networkDocument" @update:model-value="value => setField(['exit_id'], value)" />
                <q-input :model-value="numericText(['maximum_fraction'])" label="Facteur maximal de soutirage"
                  hide-bottom-space type="number" step="any" min="0" dark outlined class="col-12 col-sm-6" :disable="busy"
                  :error="Boolean(numericError(['maximum_fraction']))" :error-message="numericError(['maximum_fraction'])"
                  @update:model-value="value => setNumber(['maximum_fraction'], value, nonnegative)" />
              </div>
              <p class="text-caption text-grey-4 q-mb-none">1 correspond au soutirage nominal. Pour tester jusqu’à 10 % de plus, saisissez 1,10. La sortie doit avoir un soutirage dans la nomination.</p>
            </q-card-section>
            <q-expansion-item v-if="mode !== 'contingency' || draftObject.mode === 'adjustable_controls'"
              icon="tune" label="Paramètres de recherche NoVa" class="q-mx-sm">
              <q-card-section>
              <div class="row q-col-gutter-md">
                <q-input v-for="field in searchFields" :key="field.key" :label="field.label"
                  :model-value="numericText(['search', field.key])" type="number" :step="field.key === 'mass_tolerance_kg_s' ? 'any' : 1"
                  dark outlined class="col-12 col-sm-6 col-lg-3" :disable="busy"
                  :error="Boolean(numericError(['search', field.key]))" :error-message="numericError(['search', field.key])"
                  @update:model-value="value => setNumber(['search', field.key], value, number => validSearch(field.key, number))" />
              </div>
              </q-card-section>
            </q-expansion-item>
          </template>
          <q-card-section v-if="hasPendingNumbers" class="text-amber-3" role="status">
            Corrigez la saisie ou rétablissez la dernière valeur valide avant de changer de configuration.
            <q-btn flat no-caps label="Annuler les saisies invalides" @click="numericEdits = {}" />
          </q-card-section>
          <q-card-section v-else-if="guidedIssue && draftObject" class="text-caption text-grey-4" aria-live="polite">{{ guidedIssue }}</q-card-section>
        </template>
        <q-card-section v-show="!guided || tab === 'json'">
          <q-input :model-value="input" type="textarea" :label="inputLabel" dark outlined :disable="busy"
            @update:model-value="editJson"
            input-style="min-height: 16rem; font-family: monospace" />
        </q-card-section>
        <q-card-actions>
          <q-btn type="submit" color="primary" icon="play_arrow" label="Calculer"
            :disable="(!batch && !networkId) || !input.trim() || !maySubmit || hasPendingNumbers || (guided && tab === 'fields' && !!guidedIssue)" :loading="busy" />
          <q-btn flat label="Enregistrer la configuration JSON" :disable="!input.trim() || busy || hasPendingNumbers"
            @click="saveConfiguration" />
        </q-card-actions>
        <q-card-section v-if="accessNotice" class="text-caption text-grey-4">{{ accessNotice }}</q-card-section>
      </q-form>
    </q-card>
    <q-card v-if="results.length" aria-live="polite" flat bordered class="bg-dark text-grey-2">
      <q-list dark separator>
        <q-item v-for="(outcome, index) in results" :key="index" class="outcome">
          <q-item-section v-if="'result' in outcome">
            <StudyOutcome v-if="['comparison', 'contingency', 'capacity'].includes(outcome.kind)"
              :kind="outcome.kind" :result="outcome.result" />
            <q-item-label v-else>{{ outcome.kind }} · {{ statusLabel(outcome.result.status) }}</q-item-label>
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
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { demoLabel, demoProfile } from 'src/utils/demoNominations';
import { presets, statusLabel } from 'src/utils/studyLabels';
import StudyOutcome from 'src/components/StudyOutcome.vue';
import { useStudyNetwork } from 'src/composables/studyNetwork';
import { canEditStudies, canValidateNominations } from 'src/services/access';
import {
  apiV2, type CalibrationRequest, type CapacityRequest, type ComparisonRequest, type ContingencyRequest,
  type NetworkCatalog, type NetworkDocument, type NovaRequest, type SavedExportView, type SteadyRequest, type TransientRequest,
} from 'src/services/apiV2';
import { downloadBlob } from 'src/utils/downloadBlob';
import { formatApiError } from 'src/utils/importError';
import {
  availableOutages, basicSearch, isInlineNomination, nominationIssue, readField, readOutages, representable, requestObject,
  searchFields, updateControlMode, updateField, validSearch, inputScale, type ControlMode,
} from 'src/utils/requestFields';

const props = defineProps<{ mode: 'batch' | 'calibration' | 'contingency' | 'comparison' | 'capacity' }>();
const { choose, remember } = useStudyNetwork();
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
const introductions = {
  batch: 'Regroupez plusieurs études et consultez le statut de chaque calcul.',
  calibration: 'Ajustez les paramètres d’un modèle à partir de mesures et de points de fonctionnement.',
  contingency: 'Évaluez les effets de la perte d’un ouvrage, à commandes maintenues ou réajustées.',
  comparison: 'Rejouez deux nominations sur le même réseau avec les mêmes paramètres de recherche NoVa (IPOPT).',
  capacity: 'Estimez la marge de soutirage d’une sortie pour une nomination donnée.',
};
const title = computed(() => titles[props.mode]);
const introduction = computed(() => introductions[props.mode]);
const inputLabel = computed(() => labels[props.mode]);
const batch = computed(() => props.mode === 'batch');
const guided = computed(() => props.mode === 'contingency' || props.mode === 'comparison' || props.mode === 'capacity');
const tab = ref<'fields' | 'json'>('fields');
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
const submitting = ref(false);
const fileLoading = ref(false);
const busy = computed(() => submitting.value || fileLoading.value);
const error = ref('');
const results = ref<Outcome[]>([]);
let draftRevision = 0;
watch([networkId, input, inputFile], () => {
  draftRevision++;
  results.value = [];
}, { flush: 'sync' });
const lifetime = new AbortController();
const networkIds = computed(() => catalog.value?.networks.map(item => item.id) ?? []);
const selectedNetwork = computed(() => catalog.value?.networks.find(item => item.id === networkId.value));
const nominations = computed(() => selectedNetwork.value?.nomination_ids ?? []);
const draftObject = computed(() => {
  try {
    return requestObject(JSON.parse(input.value));
  } catch {
    return undefined;
  }
});
const networkDocument = ref<NetworkDocument>();
const profile = computed(() => demoProfile(selectedNetwork.value, networkDocument.value));
const nominationLabel = (id: string) => demoLabel(profile.value, id);
const networkError = ref('');
const nodeIds = computed(() => networkDocument.value?.network.nodes.map(node => node.id) ?? []);
const boundaryNodes = computed(() => networkDocument.value?.network.nodes.filter(node => node.kind !== 'interior')
  .map(node => node.id) ?? []);
const exitNodes = computed(() => networkDocument.value?.network.nodes.filter(node => node.kind === 'exit').map(node => node.id) ?? []);
const nominationForms = computed(() => props.mode !== 'comparison'
  ? [{ key: 'nomination', title: 'Nomination', label: 'Nomination du réseau', suffix: '' }]
  : [{ key: 'first', title: 'Première nomination', label: 'Première nomination du réseau', suffix: ' (nomination 1)' },
     { key: 'second', title: 'Seconde nomination', label: 'Seconde nomination du réseau', suffix: ' (nomination 2)' }]);
const controlModes = [
  { label: 'Commandes figées', value: 'fixed_controls' },
  { label: 'Commandes réajustables', value: 'adjustable_controls' },
];
type FixedField = 'pressure_pa_abs' | 'mass_injection_kg_s';
const fixedFields = [
  { key: 'pressure_pa_abs', label: 'Pression imposée', nodeLabel: 'Nœud de pression imposée', unit: 'bar abs' },
  { key: 'mass_injection_kg_s', label: 'Injection ou soutirage imposé', nodeLabel: 'Nœud de débit imposé', unit: 'kg/s' },
] as const;
const fixedNodes = ref<Record<FixedField, string | undefined>>({ pressure_pa_abs: undefined, mass_injection_kg_s: undefined });
const numericEdits = ref<Record<string, { text: string; error: string }>>({});
const hasPendingNumbers = computed(() => guided.value && !!Object.keys(numericEdits.value).length);
const precisionError = 'Un nombre dépasse la précision de la saisie dans le navigateur. Conservez le JSON original.';

const catalogueOutages = computed(() => networkDocument.value ? availableOutages(networkDocument.value.network) : []);
const selectedOutages = computed(() => readOutages(draftObject.value?.outages));
const outageOptions = computed(() => {
  const known = new Set(catalogueOutages.value.map(item => item.value));
  const outside = (selectedOutages.value ?? []).filter(item => !known.has(item.value));
  return [...catalogueOutages.value, ...outside.map(item => ({ ...item, label: `${item.label} (hors catalogue)` }))];
});

const guidedIssue = computed(() => {
  if (!guided.value) return '';
  const request = draftObject.value;
  if (!request) return 'Corrigez la configuration JSON.';
  if (!representable(request)) return precisionError;
  if (!networkId.value) return 'Choisissez un réseau.';
  if (Object.hasOwn(request, 'network_id') && request.network_id !== networkId.value) {
    return 'Le réseau déclaré dans le JSON doit correspondre au réseau de l’étude.';
  }
  if (networkError.value) return networkError.value;
  if (!networkDocument.value) return 'Lecture de la topologie du réseau…';
  if (Object.keys(numericEdits.value).length) return 'Corrigez les valeurs signalées avant de calculer.';
  for (const form of nominationForms.value) {
    const issue = nominationIssue(request[form.key], profile.value?.nomination_ids, nominations.value, boundaryNodes.value);
    if (issue) return issue;
  }
  if (props.mode === 'capacity') {
    if (typeof request.exit_id !== 'string' || !exitNodes.value.includes(request.exit_id)) {
      return 'Choisissez une sortie du réseau.';
    }
    if (typeof request.maximum_fraction !== 'number' || !nonnegative(request.maximum_fraction)) {
      return 'Renseignez une fraction maximale finie et positive ou nulle.';
    }
    const boundaries = requestObject(readField(request, ['nomination', 'boundaries']));
    if (boundaries) {
      const exit = requestObject(boundaries[request.exit_id]);
      const min = exit?.mass_injection_kg_s ?? exit?.min_mass_injection_kg_s;
      const max = exit?.mass_injection_kg_s ?? exit?.max_mass_injection_kg_s;
      if (typeof min !== 'number' || typeof max !== 'number' || !finite(min) || !finite(max) || min >= 0 || max > 0 || min > max) {
        return 'La sortie doit avoir des bornes de soutirage compatibles dans la nomination JSON.';
      }
    }
  }
  if (props.mode === 'contingency') {
    const outages = selectedOutages.value;
    const available = new Set(catalogueOutages.value.map(item => item.value));
    if (!outages?.length || new Set(outages.map(item => item.value)).size !== outages.length ||
        outages.some(item => !available.has(item.value))) return 'Choisissez des indisponibilités distinctes sur ce réseau.';
    if (request.mode === 'fixed_controls') {
      if (request.search != null) return 'Les commandes figées ne prennent pas de paramètres de recherche.';
      const pressures = requestObject(readField(request, ['fixed_conditions', 'pressure_pa_abs']));
      const flows = readField(request, ['fixed_conditions', 'mass_injection_kg_s']);
      if (!pressures || !Object.keys(pressures).length || Object.entries(pressures).some(([id, value]) =>
        !nodeIds.value.includes(id) || typeof value !== 'number' || !positive(value))) {
        return 'Renseignez au moins une pression imposée positive. Chaque composante doit disposer d’une référence de pression.';
      }
      if (flows != null && (!requestObject(flows) || Object.entries(flows).some(([id, value]) =>
        !boundaryNodes.value.includes(id) || typeof value !== 'number' || !finite(value)))) {
        return 'Vérifiez les débits imposés sur les nœuds de frontière.';
      }
      return '';
    }
    if (request.mode !== 'adjustable_controls') return 'Choisissez le mode de commandes après l’indisponibilité.';
    if (request.fixed_conditions != null) return 'Les commandes réajustables n’utilisent pas de conditions figées.';
  }
  return searchFields.some(({ key }) => !validSearch(key, readField(request, ['search', key])))
    ? 'Renseignez des budgets de recherche entiers positifs, une graine valide et une tolérance positive.' : '';
});

watch(() => guided.value ? networkId.value : undefined, async (id, _, onCleanup) => {
  networkDocument.value = undefined;
  networkError.value = '';
  fixedNodes.value = { pressure_pa_abs: undefined, mass_injection_kg_s: undefined };
  if (!id) return;
  const request = new AbortController();
  onCleanup(() => request.abort());
  try {
    const current = await apiV2.readNetwork(id, request.signal);
    if (current.network_id !== id) throw new Error('La topologie reçue ne correspond pas au réseau sélectionné.');
    if (!request.signal.aborted) networkDocument.value = current;
  } catch (failure) {
    if (!request.signal.aborted) networkError.value = formatApiError(failure);
  }
});

function pretty(value: unknown): string {
  return JSON.stringify(value, null, 2);
}

function reset() {
  const nomination = { nomination_id: nominations.value[0] ?? '', verification_pressure_node: '', verification_initial_pressure_pa_abs: 6e6 };
  const sample = canValidateNominations.value && !canEditStudies.value
    ? { kind: 'nova', request: { network_id: networkId.value ?? '', preset: 'gaz_h', nomination, search: basicSearch } }
    : { kind: 'steady', request: { network_id: networkId.value ?? '', preset: 'gaz_h', conditions: { pressure_pa_abs: {} } } };
  const setup = { network_id: networkId.value, preset: 'gaz_h' };
  const draft = {
    batch: [sample],
    calibration: { preset: 'gaz_h', parameters: [], measurements: [], operating_points: [] },
    contingency: {
      ...setup, mode: 'fixed_controls', nomination: { nomination_id: nominations.value[0] },
      fixed_conditions: { pressure_pa_abs: {}, mass_injection_kg_s: {}, stations: {} }, outages: [],
    },
    comparison: { ...setup, first: { nomination_id: nominations.value[0] }, second: { nomination_id: nominations.value[1] }, search: basicSearch },
    capacity: { ...setup, nomination: { nomination_id: nominations.value[0] }, search: basicSearch, exit_id: '', maximum_fraction: 1 },
  };
  input.value = pretty(draft[props.mode]);
}

function configuredRequest(parsed: unknown): Draft['request'] {
  const request = requestObject(parsed);
  if (!request) throw new Error('Saisir un objet JSON.');
  if (guided.value && Object.hasOwn(request, 'network_id')) return { ...request };
  return networkId.value ? { ...request, network_id: networkId.value } : { ...request };
}

function rememberNetwork() {
  if (catalog.value && networkId.value && networkIds.value.includes(networkId.value)) remember(networkId.value);
}

function selectNetwork(value: string) {
  networkId.value = value;
  rememberNetwork();
  numericEdits.value = {};
  if (!guided.value || !input.value.trim()) {
    reset();
  } else if (draftObject.value) {
    setField(['network_id'], networkId.value);
  }
}

function fromJson(body: unknown) {
  const id = requestObject(body)?.network_id;
  if (!batch.value && typeof id === 'string') {
    networkId.value = id;
    rememberNetwork();
  }
}

function editJson(value: string | number | null) {
  input.value = String(value ?? '');
  numericEdits.value = {};
  if (guided.value) fromJson(draftObject.value);
}

function fieldText(path: string[]): string {
  const value = readField(draftObject.value, path);
  return typeof value === 'string' ? value : '';
}

function setField(path: string[], value: unknown) {
  error.value = '';
  try {
    if (!draftObject.value) throw new Error('Corrigez la configuration JSON.');
    if (!representable(draftObject.value)) throw new Error(precisionError);
    input.value = pretty(updateField(draftObject.value, path, value));
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

function fixedPath(key: FixedField): string[] {
  return ['fixed_conditions', key, fixedNodes.value[key] ?? ''];
}

function selectFixedNode(key: FixedField, value: string) {
  if (hasPendingNumbers.value) return;
  fixedNodes.value[key] = value;
}

function countFixed(key: FixedField): number {
  return Object.keys(requestObject(readField(draftObject.value, ['fixed_conditions', key])) ?? {}).length;
}

function numericText(path: string[]): string {
  const edit = numericEdits.value[JSON.stringify(path)];
  const value = readField(draftObject.value, path);
  return edit?.text ?? (typeof value === 'number' ? String(value / inputScale(path)) : '');
}

function numericError(path: string[]): string | undefined {
  return numericEdits.value[JSON.stringify(path)]?.error;
}

function finite(value: number): boolean {
  return Number.isFinite(value);
}

function positive(value: number): boolean {
  return finite(value) && value > 0;
}

function nonnegative(value: number): boolean {
  return finite(value) && value >= 0;
}

function setNumber(path: string[], value: string | number | null, valid: (number: number) => boolean, optional = false) {
  const text = String(value ?? '').trim();
  const key = JSON.stringify(path);
  if (!text && optional) {
    delete numericEdits.value[key];
    setField(path, undefined);
    return;
  }
  const number = Number(text) * inputScale(path);
  if (!text || !valid(number)) {
    results.value = [];
    numericEdits.value[key] = { text, error: 'Valeur numérique invalide pour ce champ.' };
    return;
  }
  delete numericEdits.value[key];
  setField(path, number);
}

function selectControlMode(mode: ControlMode) {
  if (!draftObject.value) return;
  error.value = '';
  try {
    if (!representable(draftObject.value)) throw new Error(precisionError);
    input.value = pretty(updateControlMode(draftObject.value, mode));
    numericEdits.value = {};
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

function selectOutages(values: string[]) {
  const options = new Map([...catalogueOutages.value, ...(selectedOutages.value ?? [])].map(item => [item.value, item.outage]));
  const selected = values.map(value => options.get(value));
  if (selected.some(item => item === undefined)) return;
  setField(['outages'], selected);
}

async function loadFile(file: File | null) {
  if (!file || busy.value || hasPendingNumbers.value) return;
  fileLoading.value = true;
  error.value = '';
  try {
    const text = await file.text();
    const next: unknown = JSON.parse(text);
    if (inputFile.value !== file || lifetime.signal.aborted) return;
    fromJson(next);
    input.value = guided.value ? text : pretty(next);
    numericEdits.value = {};
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    fileLoading.value = false;
  }
}

function saveConfiguration() {
  if (hasPendingNumbers.value) return;
  let payload: unknown;
  let original = false;
  try {
    payload = JSON.parse(input.value);
    const request = requestObject(payload);
    original = guided.value && !!request && Object.hasOwn(request, 'network_id');
    if (guided.value && !original && !representable(request)) throw new Error(precisionError);
    if (!batch.value) payload = configuredRequest(payload);
  } catch (failure) {
    error.value = formatApiError(failure);
    return;
  }
  downloadBlob(new Blob([original ? input.value : pretty(payload)], { type: 'application/json' }), `gazflow-${props.mode}.json`);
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
  if (busy.value || hasPendingNumbers.value || !maySubmit.value) return;
  if (guided.value && tab.value === 'fields' && guidedIssue.value) return;
  submitting.value = true;
  const revision = draftRevision;
  results.value = [];
  error.value = '';
  try {
    const parsed = JSON.parse(input.value);
    if (guided.value && !representable(parsed)) throw new Error(precisionError);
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
        const result = await dispatch(draft);
        if (lifetime.signal.aborted || revision !== draftRevision) break;
        results.value.push({ kind: draft.kind, result });
      } catch (failure) {
        if (!lifetime.signal.aborted && revision === draftRevision) results.value.push({ kind: draft.kind, reason: formatApiError(failure) });
      }
    }
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    submitting.value = false;
  }
}

onMounted(async () => {
  try {
    catalog.value = await apiV2.listNetworks(lifetime.signal);
    networkId.value ??= choose(catalog.value.networks);
    rememberNetwork();
    if (!input.value.trim()) reset();
  } catch (failure) {
    if (!lifetime.signal.aborted) error.value = formatApiError(failure);
  }
});
onUnmounted(() => lifetime.abort());
</script>

<style scoped>
.request-fields > * + * { margin-top: 10px; }
.request-fields + .request-fields { padding-top: 6px; }
.request-fields > .row { margin-top: -6px; }
.request-fields :deep(.q-field__bottom) { padding-top: 4px; }

pre { max-height: 28rem; overflow: auto; }
.outcome { overflow-wrap: anywhere; }
@media (max-width: 850px) {
  .outcome { flex-direction: column; gap: .75rem; }
  .outcome .q-item__section--side { align-items: flex-start; padding-inline: 0; }
}
</style>
