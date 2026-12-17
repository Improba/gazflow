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
          ? 'Vérifiez si le réseau peut assurer les débits demandés dans les limites de pression.'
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
        <h2 ref="verdict" tabindex="-1" class="text-h6 q-my-none" :class="steady ? 'text-teal-3' : 'text-amber-3'">{{ resultLabel }}</h2>
        <p v-if="nova?.verdict === 'not_found'" class="q-my-xs">La recherche n’a pas abouti. La faisabilité reste indéterminée.</p>
        <p v-if="archived" class="text-grey-4">Résultat archivé.<template v-if="!readOnly"> Le formulaire prépare un nouveau calcul.</template></p>
        <p v-else-if="outdated" class="text-amber-3">Les paramètres ont changé. Le résultat ci-dessous correspond au calcul précédent.</p>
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
        <div class="text-caption text-grey-4">Calcul <code>{{ compactStudyId(result.run_id) }}</code></div>
        <div v-if="canEditStudies && network && !outdated && result.model_stamp.network_sha256 === network.network_sha256" class="row q-gutter-sm q-mt-sm">
          <q-btn v-for="action in nextSteps" :key="action.name" outline no-caps color="cyan-3"
            :label="action.label" :to="{ name: action.name, query: { network: network.network_id } }" />
        </div>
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
        <ul class="q-my-none">
          <li v-for="(diagnostic, index) in diagnostics" :key="index">{{ diagnostic }}</li>
        </ul>
      </q-card-section>
      <q-card-section v-if="attempts.length">
        <q-markup-table dark flat wrap-cells>
          <caption class="text-left text-weight-medium q-pa-sm">Configurations examinées</caption>
          <thead>
            <tr>
              <th scope="col" class="text-left">Configuration et décisions</th>
              <th scope="col" class="text-left">Résultat</th>
              <th scope="col" class="text-left">Diagnostic</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(attempt, index) in attempts" :key="index">
              <td>
                {{ attempt.label }}
                <ul v-if="Object.keys(attempt.choices ?? {}).length" class="q-my-xs q-pl-md">
                  <li v-for="(choice, group) in attempt.choices" :key="group">{{ group }} · {{ choice }}</li>
                </ul>
              </td>
              <td>{{ attempt.verified ? 'Vérifiée' : 'Écartée' }}</td>
              <td>{{ attempt.reason ?? 'Aucun écart relevé' }}</td>
            </tr>
          </tbody>
        </q-markup-table>
      </q-card-section>
      <q-card-actions>
        <q-btn flat icon="download" label="Résultat JSON" @click="download(result.run_id, 'json')" />
        <q-btn flat icon="archive" label="Archive ZIP" @click="download(result.run_id, 'zip')" />
        <q-btn flat icon="folder_open" label="Ouvrir dans les archives"
          :to="{ name: 'exports', query: { run: result.run_id } }" />
        <q-btn flat icon="map" label="Voir sur la carte" :to="{ name: 'map', query: { run: result.run_id } }" />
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
import { exitPressure } from 'src/utils/exitPressure';
import { useRoute } from 'vue-router';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import { canEditStudies, canValidateNominations } from 'src/services/access';
import {
  apiV2, type ExportFormat, type NetworkCatalog, type NetworkDocument, type NovaResponse, type SteadyRequest, type SteadyResponse,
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
const nominationIds = computed(() => {
  const entry = catalog.value?.networks.find(item => item.id === networkId.value);
  return entry?.nomination_ids ?? [];
});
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
watch([studyKind, preset, pressureBar, nominationId, pressureNode, multiplier, fuel, conditionsText, modelText], () => {
  if (result.value) outdated.value = true;
}, { flush: 'sync' });
const showPressureInputs = computed(() => !usingDemoProfile.value);
const pressureLabel = computed(() => studyKind.value === 'steady' ? 'Pression imposée' : 'Pression initiale de recherche');
const pressureNodes = computed(() => network.value?.network.nodes
  .filter(node => studyKind.value === 'steady' || node.kind !== 'interior').map(node => node.id) ?? []);
const canLaunchStudy = computed(() => studyKind.value === 'steady' ? canEditStudies.value : canValidateNominations.value);
const canRun = computed(() => {
  if (
    busy.value || !canLaunchStudy.value || !network.value || (showPressureInputs.value &&
    (!pressureNode.value || !Number.isFinite(pressureBar.value) || pressureBar.value <= 0))
  ) return false;
  return studyKind.value === 'steady' ||
    (!!nominationId.value && Number.isFinite(multiplier.value) && multiplier.value >= 0);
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
function bar(pa: number) {
  const magnitude = Math.abs(pa);
  if (magnitude > 0 && magnitude < 1) return (pa / 1e5).toExponential(2).replace('.', ',');
  return (pa / 1e5).toLocaleString('fr-FR', { minimumFractionDigits: 2, maximumFractionDigits: 5 });
}
const replayId = computed(() => nova.value?.verdict === 'feasible' ? nova.value.replay_run_id : undefined);
const diagnostics = computed(() => nova.value?.verdict === 'not_found' ? nova.value.search_diagnostics : []);
const attempts = computed(() => result.value && 'outcome' in result.value ? result.value.search?.attempts ?? [] : []);
const resultLabel = computed(() => {
  switch (nova.value?.verdict) {
    case 'feasible': return 'Nomination vérifiée';
    case 'infeasible': return 'Infaisabilité démontrée';
    case 'not_found': return 'Aucun point vérifié trouvé';
  }
  switch (result.value?.status) {
    case 'converged': return 'Calcul stationnaire convergé';
    case 'not_converged': return 'Calcul non convergé';
    default: return 'Problème mal posé';
  }
});
const message = computed(() => {
  if (nova.value?.verdict === 'infeasible') return nova.value.reason;
  if (result.value && 'reason' in result.value) return result.value.reason;
  return undefined;
});
async function selectNetwork(id: string) {
  const selection = ++selectionRequest;
  network.value = undefined;
  result.value = undefined;
  replay.value = undefined;
  pressureNode.value = undefined;
  error.value = '';
  nominationId.value = nominationIds.value.find(item => item === 'nomination_pointe') ?? nominationIds.value[0];
  try {
    const document = await apiV2.readNetwork(id, lifetime.signal);
    if (selection === selectionRequest) {
      network.value = document;
      if (networkIds.value.includes(id)) remember(id);
    }
  } catch (failure) {
    if (selection === selectionRequest) error.value = formatApiError(failure);
  }
}

async function runStudy() {
  if (!canRun.value || !networkId.value || !network.value || busy.value) return;
  submitting.value = true;
  archived.value = false;
  outdated.value = false;
  error.value = '';
  result.value = undefined;
  replay.value = undefined;
  try {
    if (studyKind.value === 'steady' && pressureNode.value) {
      const additional = JSON.parse(conditionsText.value) as Partial<SteadyRequest['conditions']>;
      const model = modelText.value.trim()
        ? JSON.parse(modelText.value) as Required<Pick<SteadyRequest, 'model_options' | 'solver_options' | 'closure'>>
        : { preset: preset.value };
      result.value = await apiV2.simulateSteady({
        ...model,
        network_id: networkId.value,
        conditions: { ...additional, pressure_pa_abs: { ...additional.pressure_pa_abs, [pressureNode.value]: pressureBar.value * 1e5 } },
      }, lifetime.signal);
    } else if (nominationId.value) {
      const settings = { ...search, fuel: fuel.value };
      const explicitReference = usingDemoProfile.value ? {} : {
        verification_pressure_node: pressureNode.value,
        verification_initial_pressure_pa_abs: pressureBar.value * 1e5,
      };
      result.value = await apiV2.validateNomination({
        network_id: networkId.value,
        preset: preset.value,
        nomination: {
          nomination_id: nominationId.value,
          outlet_flow_multiplier: multiplier.value,
          ...explicitReference,
        },
        search: usingDemoProfile.value ? demoSearchOptions(settings, demoStationIds(network.value.network)) : settings,
      }, lifetime.signal);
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
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `${id}.${format}`;
    link.click();
    URL.revokeObjectURL(url);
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
  .study-grid:has(+ .verdict) .study-context { display: none; }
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
