<template>
  <q-page padding class="gf-page">
    <div class="gf-heading">
      <div v-if="readOnly">
        <h1>Consulter une étude</h1>
        <p>Retrouvez un calcul dans les archives pour examiner son résultat, ses limites et sa validation.</p>
      </div>
      <div v-else>
        <h1>{{ studyKind === 'nomination' ? 'Vérifier une nomination' : 'Calculer un régime stationnaire' }}</h1>
        <p>{{ studyKind === 'nomination'
          ? 'Contrôlez les débits et les pressions à chaque point pour un état du réseau.'
          : 'Fixez une pression de référence pour calculer les pressions et les débits à l’équilibre.' }}</p>
      </div>
      <q-btn :class="{ resume: !readOnly }" no-caps :outline="!readOnly" :color="readOnly ? 'primary' : 'cyan-3'" icon="folder_open" label="Reprendre une étude" :to="{ name: 'exports' }" />
    </div>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>

    <div v-if="readOnly && !result" class="read-network">
      <q-select v-model="networkId" :options="networkIds" label="Réseau" dark outlined
        :loading="loadingCatalog" :disable="busy" @update:model-value="selectNetwork" />
      <NetworkOverview v-if="network" :document="network" />
    </div>
    <div v-if="!readOnly" class="study-grid">
    <q-card flat bordered class="bg-dark text-grey-2 setup">
      <q-tabs v-model="studyKind" align="left" active-color="blue-3">
        <q-tab name="nomination" label="Nomination" no-caps :disable="busy" />
        <q-tab name="steady" label="Stationnaire" no-caps :disable="busy" />
      </q-tabs>
      <q-separator />

      <q-card-section>
        <div class="row q-col-gutter-md">
          <q-select v-model="networkId" :options="networkIds" label="Réseau" dark outlined class="col-12 col-sm-6"
            :loading="loadingCatalog" :disable="busy" @update:model-value="selectNetwork" />
          <q-select v-model="preset" :options="presets" label="Composition du gaz" dark outlined class="col-12 col-sm-6"
            emit-value map-options :disable="busy" />
        </div>
      </q-card-section>

      <q-form @submit="runStudy">
        <q-card-section v-if="studyKind === 'nomination'" class="row q-col-gutter-md">
          <q-select v-model="nominationId" :options="nominationIds" :option-label="nominationLabel" label="Nomination"
            class="col-12 col-sm-6" dark outlined :disable="busy" />
          <q-input v-model.number="multiplier" label="Coefficient des soutirages" class="col-12 col-sm-6"
            min="0" step="any" type="number" dark outlined :disable="busy" />
          <q-select v-model="fuel" :options="fuelOptions" label="Gaz combustible des stations"
            class="col-12" emit-value map-options dark outlined :disable="busy" />
          <div v-if="!nominationIds.length && network" class="col-12" role="status">
            Ce réseau ne contient aucune nomination. Importez un réseau avec sa nomination ou utilisez l’onglet Stationnaire.
          </div>
          <div v-if="usingDemoProfile && examples.length" class="col-12">
            <div class="demo-help">
              <strong>Exemple GasLib-11</strong>
              <p>Les exemples règlent le gaz sur G20 et le coefficient à 1. La recherche démarre à 60 bar abs sur entry01.</p>
              <div class="row q-gutter-sm">
                <q-btn v-for="example in examples" :key="example.id" dense no-caps flat color="cyan-3" :label="example.label"
                  :disable="busy" @click="loadExample(example.id)" />
              </div>
            </div>
          </div>
        </q-card-section>
        <q-card-section v-if="showPressureInputs" class="row q-col-gutter-md">
          <q-select v-model="pressureNode" :options="pressureNodes" label="Nœud de référence"
            class="col-12 col-sm-6" dark outlined :disable="busy" />
          <q-input v-model.number="pressureBar" :label="pressureLabel" suffix="bar abs"
            class="col-12 col-sm-6" min="0" step="any" type="number" dark outlined :disable="busy" />
        </q-card-section>
        <q-card-section v-if="studyKind === 'steady'">
          <div class="row items-center justify-between q-gutter-y-sm">
            <strong>Débits aux points du réseau</strong>
            <q-btn dense no-caps flat color="cyan-3" icon="add" label="Ajouter un débit" :disable="busy || !flowNodes.length"
              @click="flows.push({ node: '', flow: null })" />
          </div>
          <p class="text-caption text-grey-4">En kg/s, positif pour une injection et négatif pour un soutirage. Le nœud de pression équilibre le réseau.</p>
          <div v-for="(row, i) of flows" :key="i" class="flow-line">
            <q-select v-model="row.node" dark dense outlined :options="flowNodes" :label="'Point ' + (i + 1)" :disable="busy" />
            <q-input v-model.number="row.flow" dark dense outlined type="number" step="any" :label="'Débit ' + (i + 1)" suffix="kg/s" :disable="busy" />
            <q-btn flat round dense icon="delete_outline" :aria-label="'Supprimer le débit ' + (i + 1)" :disable="busy" @click="flows.splice(i, 1)" />
          </div>
          <section v-if="stationIds.length" class="station-commands" aria-label="Commandes des stations">
            <div class="row items-center justify-between q-gutter-y-sm">
              <strong>Commandes des stations · {{ stationIds.length }}</strong>
              <q-btn dense flat no-caps color="cyan-3" label="Toutes en dérivation" :disable="busy"
                @click="stationChoices = new Map(stationIds.map(id => [id, 'forced_bypass'] as const))" />
            </div>
            <p class="text-caption text-grey-4">Choisissez une commande par station. Pour la compression en service, utilisez les conditions supplémentaires.</p>
            <div class="station-list">
              <q-select v-for="id in stationIds" :key="id" :model-value="stationChoices.get(id)" :options="stationOptions"
                :label="id" dark outlined dense emit-value map-options :disable="busy"
                @update:model-value="value => stationChoices.set(id, value)" />
            </div>
          </section>
          <q-expansion-item label="Injections et commandes des organes" icon="tune">
            <q-input v-model="conditionsText" type="textarea" label="Conditions supplémentaires (JSON)"
              dark outlined :disable="busy" hint="Débits en kg/s et pressions absolues en Pa." />
            <q-input v-model="modelText" type="textarea" label="Options explicites (JSON)" dark outlined
              :disable="busy" hint="Pour la thermique ou la qualité, fournir model_options, solver_options et closure." />
          </q-expansion-item>
        </q-card-section>
        <q-card-actions>
          <q-btn type="submit" color="primary" icon="play_arrow"
            :label="studyKind === 'nomination' ? 'Vérifier la nomination' : 'Calculer le régime' "
            :disable="!canRun" :loading="submitting" />
        </q-card-actions>
        <q-card-section v-if="!canLaunchStudy" class="text-caption text-grey-4">
          {{ studyKind === 'nomination'
            ? 'La validation des nominations est réservée aux rôles Validation et Administration.'
            : 'Le calcul stationnaire est réservé aux rôles Édition et Administration.' }}
        </q-card-section>
      </q-form>
    </q-card>

    <div class="study-context">
      <NetworkOverview v-if="network" :document="network" />
      <div v-else-if="loadingCatalog" role="status">Chargement du réseau…</div>
      <router-link v-else class="follow-up" :to="{ name: 'import' }">
        <q-icon name="upload_file" />Importer un réseau
      </router-link>
      <details v-if="network && canLaunchStudy && identity?.protected === false" class="engine">
        <summary><q-icon name="terminal" aria-hidden="true" />Calcul en ligne de commande</summary>
        <template v-if="localCatalog">
          <p>Téléchargez les paramètres du formulaire. Avec le moteur installé, lancez le calcul depuis <code>back/</code> sur le même catalogue GasLib.</p>
          <code class="command">gazflow-back run calcul.json</code>
          <q-btn dense no-caps flat color="cyan-3" icon="download" label="Télécharger calcul.json"
            :disable="!canRun" @click="downloadInput" />
          <p>Le moteur contrôle la version du réseau<template v-if="studyKind === 'nomination'"> et de la nomination</template>. Les données du serveur restent sur place.</p>
        </template>
        <p v-else>Seules les études du catalogue GasLib local peuvent être exportées. Utilisez le service web pour les autres données.</p>
      </details>
      <section v-if="network && !result && canEditStudies" aria-label="Autres études sur ce réseau">
        <h2>Sur ce réseau</h2>
        <router-link v-for="action in nextSteps" :key="action.name" class="follow-up"
          :to="{ name: action.name, query: { network: network.network_id } }">
          <q-icon :name="action.icon" /><span>{{ action.label }}</span><q-icon name="chevron_right" />
        </router-link>
      </section>
    </div>
    </div>

    <q-card v-if="result" flat bordered class="bg-dark text-grey-2 verdict" aria-live="polite">
      <q-card-section>
        <div class="verdict-heading">
          <h2 ref="verdict" tabindex="-1" class="text-h6 q-my-none"
            :class="outdated ? 'text-grey-4' : nova?.verdict === 'infeasible' ? 'text-red-3' : steady ? 'text-teal-3' : 'text-amber-3'">{{ resultLabel }}</h2>
          <span class="case-label">{{ networkId }}<template v-if="submittedLabel"> · {{ submittedLabel }}</template></span>
        </div>
        <p v-if="nova?.verdict === 'not_found'" class="q-my-xs">Aucune configuration n’a été vérifiée dans les essais réalisés. Cela ne prouve pas que la livraison est impossible.</p>
        <p v-if="archived" class="text-grey-4">Résultat archivé.<template v-if="!readOnly"> Le formulaire prépare un nouveau calcul.</template></p>
        <p v-else-if="outdated" class="text-amber-3">Les paramètres ont changé. Le résultat ci-dessous correspond au calcul précédent.</p>
        <p v-if="!archived && network && result.model_stamp.network_sha256 !== network.network_sha256" role="alert" class="text-amber-3">
          L’empreinte du calcul diffère du réseau affiché. Vérifiez la révision et les limites propres à la nomination avant de poursuivre.
        </p>
        <div v-if="message" class="text-body2">{{ message }}</div>
        <div v-if="pressure?.smallest" class="pressure-summary">
          <div>
            <span>Marge minimale aux sorties</span>
            <strong :class="{ 'text-amber-3': pressure.smallest.marginPa < 0 }">{{ bar(pressure.smallest.marginPa) }} bar</strong>
          </div>
          <div>
            <span>Sortie concernée</span>
            <strong>{{ pressure.smallest.node }}</strong>
          </div>
          <div>
            <span>Pression calculée</span>
            <strong>{{ bar(pressure.smallest.pressurePa) }} bar abs</strong>
          </div>
          <div>
            <span>{{ pressure.smallest.side === 'min' ? 'Limite basse' : 'Limite haute' }} du réseau</span>
            <strong>{{ bar(pressure.smallest.boundPa) }} bar abs</strong>
          </div>
        </div>
        <p v-if="pressure?.smallest" class="text-caption text-grey-4">
          {{ pressure.observed }} sur {{ pressure.total }} sorties avec pression calculée et borne renseignée.
          Cette marge porte sur les bornes du réseau. Les exigences de la nomination sont évaluées séparément.
        </p>
        <p v-else-if="steady" class="text-amber-3">
          {{ pressure ? 'Aucune sortie ne possède à la fois une borne connue et une pression calculée.'
            : 'La révision du réseau ne permet pas de vérifier les marges de cette exécution.' }}
        </p>
        <NominationReview v-if="'outcome' in result" :result="result" />
        <div class="text-caption text-grey-4">Calcul <code>{{ compactStudyId(result.run_id) }}</code></div>
        <template v-if="canEditStudies && network && !outdated && result.model_stamp.network_sha256 === network.network_sha256">
          <p class="q-mt-md q-mb-xs text-grey-4">Poursuivre sur ce réseau · Les paramètres de la nouvelle étude restent à renseigner.</p>
          <div class="row q-gutter-sm">
          <q-btn v-for="action in nextSteps" :key="action.name" outline no-caps color="cyan-3"
            :label="action.label" :to="{ name: action.name, query: { network: network.network_id } }" />
          </div>
        </template>
      </q-card-section>
      <q-card-section v-if="steady">
        <q-expansion-item label="Pressions, débits et stations" icon="table_chart">
        <HydraulicResultsV2
          :pressure="steady.values.pressure_pa_abs" :temperature="steady.values.temperature_k"
          :mass-flow="steady.values.mass_flow_kg_s" :normal-flow="steady.values.normal_flow_m3_s"
          :reference="steady.model_stamp.model_options.reference_conditions"
          :energy="steady.values.energy_flow_w" :quality="steady.values.quality?.node_properties" :modes="steady.values.element_modes"
          :stations="steady.values.compressor_stations" />
        </q-expansion-item>
      </q-card-section>
      <q-card-section v-if="diagnostics.length">
        <details class="engine-detail">
          <summary>Journal technique de la recherche</summary>
          <ul class="q-my-none">
            <li v-for="(diagnostic, index) in diagnostics" :key="index">{{ diagnostic }}</li>
          </ul>
        </details>
      </q-card-section>
      <q-card-section v-if="attempts.length">
        <q-expansion-item icon="manage_search" :label="'Configurations examinées (' + attempts.length + ')'" :default-opened="nova?.verdict !== 'feasible'">
          <ol class="attempts">
            <li v-for="(attempt, index) in attempts" :key="index">
              <strong :class="attempt.verified ? 'text-teal-3' : 'text-grey-4'">
                Essai {{ index + 1 }} · {{ attempt.verified ? 'Vérifié' : 'Écarté' }}
              </strong>
              <div>
                <div v-for="(command, i) of describeStations(attempt.label)" :key="i">{{ command }}</div>
              </div>
              <div>
                {{ attemptSummary(attempt.verified, attempt.reason) }}
                <details class="engine-detail">
                  <summary>Décisions et diagnostic</summary>
                  <div>{{ attempt.label }}</div>
                  <ul v-if="Object.keys(attempt.choices ?? {}).length" class="q-my-xs q-pl-md">
                    <li v-for="(choice, group) in attempt.choices" :key="group">{{ group }} · {{ choice }}</li>
                  </ul>
                  <div v-if="attempt.reason">{{ attempt.reason }}</div>
                </details>
              </div>
            </li>
          </ol>
        </q-expansion-item>
      </q-card-section>
      <q-card-actions>
        <q-btn flat icon="download" label="Résultat JSON" @click="download(result.run_id, 'json')" />
        <q-btn flat icon="archive" label="Archive ZIP" @click="download(result.run_id, 'zip')" />
        <q-btn flat icon="folder_open" label="Ouvrir dans les archives"
          :to="{ name: 'exports', query: { run: result.run_id } }" />
        <q-btn v-if="steady" flat icon="map" label="Voir sur la carte" :to="{ name: 'map', query: { run: result.run_id } }" />
        <q-btn v-if="replayId" flat icon="download" label="Rejeu hydraulique ZIP" @click="download(replayId, 'zip')" />
      </q-card-actions>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { useStudyNetwork } from 'src/composables/studyNetwork';
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { presets, nominationLabel } from 'src/utils/studyLabels';
import { compactStudyId } from 'src/utils/archiveSearch';
import NetworkOverview from 'src/components/NetworkOverview.vue';
import NominationReview from 'src/components/NominationReview.vue';
import { bar, describeStations, attemptSummary } from 'src/utils/nominationReview';
import { downloadBlob } from 'src/utils/downloadBlob';
import { steadyRequest, applyStationChoices, type StationChoice } from 'src/utils/steadyForm';
import { exitPressure } from 'src/utils/exitPressure';
import { useRoute } from 'vue-router';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import { canEditStudies, canValidateNominations, identity } from 'src/services/access';
import {
  apiV2, type ExportFormat, type NetworkCatalog, type NetworkDocument, type NovaRequest, type NovaResponse, type SteadyRequest, type SteadyResponse,
} from 'src/services/apiV2';
import { formatApiError } from 'src/utils/importError';
import { demoSearchOptions, demoStationIds } from 'src/utils/demoNominations';

const { choose, remember } = useStudyNetwork();
const route = useRoute();
const readOnly = computed(() => !canEditStudies.value && !canValidateNominations.value);
const lifetime = new AbortController();
const verdict = ref<HTMLElement>();
onUnmounted(() => lifetime.abort());
async function showVerdict() {
  await nextTick();
  verdict.value?.focus({ preventScroll: true });
  verdict.value?.scrollIntoView({ block: 'start' });
}
const search = { seed: 421, max_starts: 2, max_configurations: 4, mass_tolerance_kg_s: 1e-6 };
const fuel = ref<'fixed' | 'anchor_covers_fuel'>('fixed');
const fuelOptions = [
  { value: 'fixed', label: 'Respecter les débits nominés' },
  { value: 'anchor_covers_fuel', label: 'Faire couvrir le combustible par l’entrée de référence' },
];
const studyKind = ref<'nomination' | 'steady'>(canEditStudies.value && !canValidateNominations.value ? 'steady' : 'nomination');
const catalog = ref<NetworkCatalog>();
const network = ref<NetworkDocument>();
const networkId = ref<string>();
const nominationId = ref<string>();
const pressureNode = ref<string>();
const pressureBar = ref<number>(60);
const conditionsText = ref('{}');
const modelText = ref('');
const flows = ref<{ node: string; flow: number | null }[]>([]);
const stationIds = computed(() => network.value ? demoStationIds(network.value.network) : []);
const stationChoices = ref(new Map<string, StationChoice>());
const stationOptions = [
  { value: 'forced_bypass', label: 'Dérivation forcée' },
  { value: 'stopped', label: 'Arrêt' },
  { value: 'advanced', label: 'Conditions supplémentaires' },
];
const submittedLabel = ref('');
const selectedNetwork = computed(() => catalog.value?.networks.find(item => item.id === networkId.value));
const nominationHash = computed(() => {
  const hashes = selectedNetwork.value?.local_nomination_sha256;
  const id = nominationId.value;
  return hashes && id && Object.hasOwn(hashes, id) ? hashes[id] : undefined;
});
const localCatalog = computed(() => selectedNetwork.value?.local_catalog === true &&
  (studyKind.value === 'steady' || !!nominationHash.value));
const preset = ref('gaz_h');
const multiplier = ref<number>(1);
const result = ref<NovaResponse | SteadyResponse>();
const replay = ref<SteadyResponse>();
const error = ref('');
const submitting = ref(false);
const loadingCatalog = ref(false);
const busy = computed(() => submitting.value || loadingCatalog.value);
let selectionRequest = 0;
const archived = ref(false);
const outdated = ref(false);
const nextSteps = [
  { name: 'capacity', icon: 'speed', label: 'Estimer la capacité disponible' },
  { name: 'contingency', icon: 'alt_route', label: 'Tester une indisponibilité' },
  { name: 'transient', icon: 'timeline', label: 'Simuler une journée' },
];

const networkIds = computed(() => catalog.value?.networks.map(item => item.id) ?? []);
const nominationIds = computed(() => selectedNetwork.value?.nomination_ids ?? []);
const usingDemoProfile = computed(() => (
  studyKind.value === 'nomination' && networkId.value === 'GasLib-11' &&
  ['GasLib_11_scenario', 'nomination_jour', 'nomination_pointe'].includes(nominationId.value ?? '')
));
const examples = computed(() => [
  { id: 'nomination_jour', label: 'Charger le jour' },
  { id: 'nomination_pointe', label: 'Charger la pointe' },
].filter(item => nominationIds.value.includes(item.id)));
function loadExample(id: string) {
  if (busy.value || !usingDemoProfile.value || !nominationIds.value.includes(id)) return;
  preset.value = 'g20_nominal';
  multiplier.value = 1;
  fuel.value = 'fixed';
  nominationId.value = id;
}
watch([studyKind, preset, pressureBar, nominationId, pressureNode, multiplier, fuel, conditionsText, modelText, flows, stationChoices], () => {
  if (result.value) outdated.value = true;
}, { flush: 'sync', deep: true });
const showPressureInputs = computed(() => !usingDemoProfile.value);
const pressureLabel = computed(() => studyKind.value === 'steady' ? 'Pression imposée' : 'Pression initiale de recherche');
const pressureNodes = computed(() => network.value?.network.nodes
  .filter(node => studyKind.value === 'steady' || node.kind !== 'interior').map(node => node.id) ?? []);
const flowNodes = computed(() => pressureNodes.value.filter(id => id !== pressureNode.value));
const canLaunchStudy = computed(() => studyKind.value === 'steady' ? canEditStudies.value : canValidateNominations.value);
const canRun = computed(() => {
  if (
    busy.value || !canLaunchStudy.value || !network.value || (showPressureInputs.value &&
    (!pressureNode.value || !pressureNodes.value.includes(pressureNode.value) || !Number.isFinite(pressureBar.value) || pressureBar.value <= 0))
  ) return false;
  if (studyKind.value === 'steady') return flows.value.every(row =>
    flowNodes.value.includes(row.node) && Number.isFinite(row.flow));
  return !!nominationId.value && nominationIds.value.includes(nominationId.value) &&
    Number.isFinite(multiplier.value) && multiplier.value >= 0 && (usingDemoProfile.value || Number.isFinite(pressureBar.value * 1e5));
});

const nova = computed(() => result.value && 'outcome' in result.value ? result.value.outcome : undefined);
const steady = computed(() => {
  const values = replay.value ?? result.value;
  return values?.status === 'converged' && 'values' in values ? values : undefined;
});
async function loadReplay(id: string) {
  const item = await apiV2.readRun(id, lifetime.signal);
  if (item.kind !== 'steady' || item.result.run_id !== id || item.network_id !== networkId.value ||
      item.result.model_stamp.network_sha256 !== result.value?.model_stamp.network_sha256) {
    throw new Error('Le rejeu hydraulique ne correspond pas à la version étudiée. Pressions non affichées.');
  }
  if (!lifetime.signal.aborted && replayId.value === id) replay.value = item.result;
}
const pressure = computed(() => steady.value?.values && network.value
  ? exitPressure(network.value, steady.value.model_stamp.network_sha256, steady.value.values.pressure_pa_abs)
  : undefined);
const replayId = computed(() => nova.value?.verdict === 'feasible' ? nova.value.replay_run_id : undefined);
const diagnostics = computed(() => nova.value?.verdict === 'not_found' ? nova.value.search_diagnostics : []);
const attempts = computed(() => result.value && 'outcome' in result.value ? result.value.search?.attempts ?? [] : []);
const resultLabel = computed(() => {
  switch (nova.value?.verdict) {
    case 'feasible': return 'Nomination vérifiée';
    case 'infeasible': return 'Infaisabilité démontrée';
    case 'not_found': return 'Faisabilité indéterminée';
  }
  switch (result.value?.status) {
    case 'converged': return 'Calcul stationnaire convergé';
    case 'not_converged': return 'Calcul non convergé';
    default: return 'Problème mal posé';
  }
});
const message = computed(() => {
  if (result.value && 'reason' in result.value) return result.value.reason;
  return undefined;
});
async function selectNetwork(id: string) {
  const selection = ++selectionRequest;
  network.value = undefined;
  result.value = undefined;
  replay.value = undefined;
  pressureNode.value = undefined;
  submittedLabel.value = '';
  conditionsText.value = '{}';
  modelText.value = '';
  flows.value = [];
  stationChoices.value.clear();
  pressureBar.value = 60;
  multiplier.value = 1;
  fuel.value = 'fixed';
  error.value = '';
  nominationId.value = nominationIds.value.find(item => item === 'nomination_pointe') ?? nominationIds.value[0];
  try {
    const document = await apiV2.readNetwork(id, lifetime.signal);
    if (selection === selectionRequest) {
      if (document.network_id !== id) throw new Error('La topologie reçue ne correspond pas au réseau sélectionné.');
      network.value = document;
      if (networkIds.value.includes(id)) remember(id);
    }
  } catch (failure) {
    if (selection === selectionRequest) error.value = formatApiError(failure);
  }
}

type Calculation = { kind: 'steady'; request: SteadyRequest } | { kind: 'nova'; request: NovaRequest };

function calculation(): Calculation {
  const id = networkId.value;
  const document = network.value;
  if (!id || !document || document.network_id !== id) throw new Error('Sélectionnez le réseau à étudier.');
  if (studyKind.value === 'steady') {
    if (!pressureNode.value) throw new Error('Sélectionnez le nœud de pression.');
    const request = steadyRequest(id, pressureNode.value, pressureBar.value, preset.value,
      conditionsText.value, modelText.value, flows.value);
    return { kind: 'steady', request: applyStationChoices(request, stationIds.value, stationChoices.value) };
  }
  if (!nominationId.value) throw new Error('Sélectionnez la nomination à étudier.');
  const settings = { ...search, fuel: fuel.value };
  return { kind: 'nova', request: {
    network_id: id,
    preset: preset.value,
    ...(nominationHash.value ? { nomination_sha256: nominationHash.value } : {}),
    nomination: {
      nomination_id: nominationId.value, outlet_flow_multiplier: multiplier.value,
      ...(usingDemoProfile.value ? {} : {
        verification_pressure_node: pressureNode.value,
        verification_initial_pressure_pa_abs: pressureBar.value * 1e5,
      }),
    },
    search: usingDemoProfile.value ? demoSearchOptions(settings, demoStationIds(document.network)) : settings,
  } };
}

function downloadInput() {
  if (!canRun.value || !localCatalog.value || identity.value?.protected !== false || !network.value) return;
  error.value = '';
  try {
    const input = { schema_version: 'gazflow-calculation/v1', network_sha256: network.value.network_sha256, ...calculation() };
    const blob = new Blob([JSON.stringify(input, null, 2)], { type: 'application/json' });
    if (blob.size > 2 * 1024 * 1024) throw new Error('Le fichier dépasse la limite de 2 Mio du moteur hors ligne.');
    downloadBlob(blob, 'calcul.json');
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

async function runStudy() {
  if (!canRun.value || busy.value) return;
  error.value = '';
  try {
    const input = calculation();
    submitting.value = true;
    archived.value = false;
    outdated.value = false;
    result.value = undefined;
    replay.value = undefined;
    const gas = presets.find(item => item.value === input.request.preset)?.label ?? 'Modèle personnalisé';
    submittedLabel.value = input.kind === 'nova'
      ? [nominationLabel(nominationId.value!), gas, 'Soutirages × ' + multiplier.value.toLocaleString('fr-FR')].join(' · ')
      : gas;
    if (input.kind === 'steady') {
      result.value = await apiV2.simulateSteady(input.request, lifetime.signal);
    } else {
      result.value = await apiV2.validateNomination(input.request, lifetime.signal);
      if (result.value.outcome.verdict === 'feasible') {
        await loadReplay(result.value.outcome.replay_run_id);
      }
    }
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    submitting.value = false;
    if (result.value && !error.value) await showVerdict();
  }
}

async function download(id: string, format: ExportFormat) {
  try {
    const blob = await apiV2.downloadRun(id, format);
    if (lifetime.signal.aborted) return;
    downloadBlob(blob, `${id}.${format}`);
  } catch (failure) {
    error.value = formatApiError(failure);
  }
}

onMounted(async () => {
  loadingCatalog.value = true;
  try {
    catalog.value = await apiV2.listNetworks(lifetime.signal);
    if (typeof route.query.run === 'string') {
      const archive = await apiV2.readRun(route.query.run, lifetime.signal);
      if (archive.result.run_id !== route.query.run) throw new Error('Cette archive ne correspond pas au calcul demandé.');
      archived.value = true;
      if (archive.kind !== 'steady' && archive.kind !== 'nova') {
        throw new Error('Ce calcul ne correspond pas à une nomination ou à un régime stationnaire. Ouvrez-le dans les archives.');
      }
      networkId.value = archive.network_id;
      await selectNetwork(archive.network_id);
      if (archive.kind === 'nova') {
        studyKind.value = 'nomination';
        result.value = archive.result;
        if (archive.result.outcome.verdict === 'feasible') {
          await loadReplay(archive.result.outcome.replay_run_id);
        }
      } else if (archive.kind === 'steady') {
        studyKind.value = 'steady';
        result.value = archive.result;
      }
      if (result.value) await showVerdict();
    } else {
      networkId.value = choose(catalog.value.networks);
      if (networkId.value) await selectNetwork(networkId.value);
    }
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    loadingCatalog.value = false;
  }
});
</script>

<style scoped>
.station-commands { margin-block: 16px; }
.station-list { max-height: 240px; overflow: auto; display: grid; gap: 12px; grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 1fr)); padding: 2px; }
.flow-line { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto; gap: 8px; align-items: center; margin-bottom: 12px; }
.engine { border: 1px solid var(--gf-rule); border-radius: 9px; margin-top: 12px; padding: 12px 16px; color: #b7c9dc; }
.engine summary { cursor: pointer; color: #dce8f4; font-weight: 500; }
.engine summary i { margin: 0 6px; color: var(--gf-accent); font-size: 19px; }
.engine p { margin: 10px 0 2px; font-size: 13px; }
.command { display: block; padding: 9px; margin-block: 10px 4px; background: #0b1825; overflow-wrap: anywhere; color: #8de7d7; }
.engine-detail { overflow-wrap: anywhere; color: #b6ccde; }
.engine-detail summary { color: #83d8ea; cursor: pointer; margin-block: 4px; }
.attempts { padding: 0; margin: 0; }
.attempts > li { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 235px), 1fr)); gap: 8px; overflow-wrap: anywhere; padding: 14px; border-top: 1px solid var(--gf-rule); }
.verdict-heading { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 6px; }
.case-label { color: #b6ccde; overflow-wrap: anywhere; }
.read-network { display: grid; max-width: 32rem; gap: 16px; }
.verdict h2 { scroll-margin-top: 85px; }
.verdict h2:focus { outline: none; }
.study-grid { display: grid; grid-template-columns: minmax(0, 1.65fr) minmax(285px, 1fr); align-items: start; gap: 24px; }
.study-grid > * { min-width: 0; }
.setup { padding: 6px 6px 2px; }
.setup .q-card__actions { border-top: 1px solid var(--gf-rule); padding-top: 18px; }
.setup .q-tabs { padding-inline: 8px; }
.setup :deep(.q-field__bottom) { padding-inline: 0; }
.demo-help { padding: 14px 16px 10px; background: #102b38; color: #b5cddb; border-radius: 8px; line-height: 1.5; }
.demo-help strong { font-weight: 500; color: #d7ecf6; }
.demo-help p { margin: 4px 0 8px; }
.study-context h2 { color: #bdd2e5; font-size: 15px; font-weight: 500; margin: 24px 0 6px; line-height: 1.5; letter-spacing: 0; }
.follow-up { display: flex; padding: 13px 0; gap: 12px; align-items: center; text-decoration: none; color: #dce8f4; font-weight: 500; }
.follow-up + .follow-up { border-top: 1px solid var(--gf-rule); }
.follow-up:hover, .follow-up .q-icon { color: var(--gf-accent); }
.follow-up .q-icon { font-size: 18px; }
.follow-up .q-icon:last-child { margin-left: auto; color: #85a0b7; }
.pressure-summary { display: grid; grid-template-columns: repeat(auto-fit, minmax(175px, 1fr)); gap: 16px; margin: 16px 0 10px; }
.pressure-summary span { display: block; color: #a7bfd1; font-size: 13px; }
.pressure-summary strong { font-size: 18px; font-weight: 500; overflow-wrap: anywhere; }
@media (max-width: 860px) {
  .study-grid { grid-template-columns: 1fr; gap: 16px; }
  .study-grid:has(+ .verdict) .study-context :deep(.overview) { display: none; }
  .setup { padding: 0; }
}
@media (max-width: 599px) {
  .resume { display: none; }
  .setup .q-form > .q-card__section:first-child { padding-top: 0; }
  .setup .q-card__actions .q-btn { width: 100%; }
  .demo-help { padding: 10px 12px 8px; }
  .demo-help p { font-size: 13px; }
}
</style>
