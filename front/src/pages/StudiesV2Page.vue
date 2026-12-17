<template>
  <q-page padding class="q-gutter-md">
    <h1 class="text-h5 q-mb-none">Études v2</h1>
    <q-banner v-if="error" class="bg-red-10 text-red-1" role="alert">{{ error }}</q-banner>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-card-section>
        <div class="row q-col-gutter-md">
          <q-select v-model="networkId" :options="networkIds" label="Réseau" dark outlined class="col-12 col-sm-6"
            :loading="loadingCatalog" :disable="busy" @update:model-value="selectNetwork" />
          <q-select v-model="preset" :options="presets" label="Composition du gaz" dark outlined class="col-12 col-sm-6"
            emit-value map-options :disable="busy" />
        </div>
      </q-card-section>

      <q-tabs v-model="studyKind" align="left" active-color="blue-3">
        <q-tab name="nomination" label="Nomination" no-caps :disable="busy" />
        <q-tab name="steady" label="Stationnaire" no-caps :disable="busy" />
      </q-tabs>
      <q-separator />

      <q-form @submit="runStudy">
        <q-card-section v-if="studyKind === 'nomination'" class="row q-col-gutter-md">
          <q-select v-model="nominationId" :options="nominationIds" :option-label="nominationLabel" label="Nomination"
            class="col-12 col-sm-6" dark outlined :disable="busy" />
          <q-input v-model.number="multiplier" label="Coefficient des soutirages" class="col-12 col-sm-6"
            min="0" step="any" type="number" dark outlined :disable="busy" />
          <q-select v-model="fuel" :options="fuelOptions" label="Gaz combustible des stations"
            class="col-12 col-sm-6" emit-value map-options dark outlined :disable="busy" />
          <div v-if="usingDemoProfile" class="col-12 text-body2">
            Profil GasLib-11. Recherche initialisée à 60 bar absolus sur entry01.
            <span v-if="nominationId === 'nomination_pointe' || nominationId === 'nomination_jour'">
              Pour reproduire les démos du jour et de pointe, choisir « G20, méthane pur » et un coefficient de 1.
            </span>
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
          <q-btn type="submit" color="primary" icon="play_arrow" label="Calculer"
            :disable="!canRun" :loading="busy" />
        </q-card-actions>
        <q-card-section v-if="!canLaunchStudy" class="text-caption text-grey-4">
          {{ studyKind === 'nomination'
            ? 'La validation des nominations est réservée aux rôles Validation et Administration.'
            : 'Le calcul stationnaire est réservé aux rôles Édition et Administration.' }}
        </q-card-section>
      </q-form>
    </q-card>

    <q-card v-if="result" flat bordered class="bg-dark text-grey-2" aria-live="polite">
      <q-card-section>
        <div class="text-h6">{{ resultLabel }}</div>
        <div v-if="message" class="text-body2">{{ message }}</div>
        <div class="text-caption">Calcul {{ result.run_id }} · {{ result.model_stamp.eos_evaluation }}</div>
      </q-card-section>
      <q-card-section v-if="steady">
        <HydraulicResultsV2
          :pressure="steady.values.pressure_pa_abs" :temperature="steady.values.temperature_k"
          :mass-flow="steady.values.mass_flow_kg_s" :normal-flow="steady.values.normal_flow_m3_s"
          :reference="steady.model_stamp.model_options.reference_conditions"
          :energy="steady.values.energy_flow_w" :quality="steady.values.quality?.node_properties" :modes="steady.values.element_modes"
          :stations="steady.values.compressor_stations" />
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
        <q-btn flat icon="map" label="Voir sur la carte" :to="{ name: 'map', query: { run: result.run_id } }" />
        <q-btn v-if="replayId" flat icon="download" label="Rejeu hydraulique ZIP" @click="download(replayId, 'zip')" />
      </q-card-actions>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { useRoute } from 'vue-router';
import HydraulicResultsV2 from 'src/components/HydraulicResultsV2.vue';
import { canEditStudies, canValidateNominations } from 'src/services/access';
import {
  apiV2, type ExportFormat, type NetworkCatalog, type NetworkDocument, type NovaResponse, type SteadyRequest, type SteadyResponse,
} from 'src/services/apiV2';
import { formatApiError } from 'src/utils/importError';
import { demoSearchOptions, demoStationIds, nominationDisplayLabel } from 'src/utils/demoNominations';

const route = useRoute();
const presets = [
  { label: 'Gaz H', value: 'gaz_h' },
  { label: 'Gaz B', value: 'gaz_b' },
  { label: 'G20, méthane pur', value: 'g20_nominal' },
  { label: 'G25', value: 'g25' },
];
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
const busy = ref(false);
const loadingCatalog = ref(false);
let selectionRequest = 0;

const networkIds = computed(() => catalog.value?.networks.map(item => item.id) ?? []);
const nominationIds = computed(() => {
  const entry = catalog.value?.networks.find(item => item.id === networkId.value);
  return entry?.nomination_ids ?? [];
});
const usingDemoProfile = computed(() => (
  studyKind.value === 'nomination' && networkId.value === 'GasLib-11' &&
  ['GasLib_11_scenario', 'nomination_jour', 'nomination_pointe'].includes(nominationId.value ?? '')
));
const showPressureInputs = computed(() => !usingDemoProfile.value);
const pressureLabel = computed(() => studyKind.value === 'steady' ? 'Pression imposée' : 'Pression initiale de recherche');
const pressureNodes = computed(() => network.value?.network.nodes
  .filter(node => studyKind.value === 'steady' || node.kind !== 'interior').map(node => node.id) ?? []);
const canLaunchStudy = computed(() => studyKind.value === 'steady' ? canEditStudies.value : canValidateNominations.value);
const canRun = computed(() => {
  if (
    !canLaunchStudy.value || !network.value || (showPressureInputs.value &&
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
    const document = await apiV2.readNetwork(id);
    if (selection === selectionRequest) network.value = document;
  } catch (failure) {
    if (selection === selectionRequest) error.value = formatApiError(failure);
  }
}

async function runStudy() {
  if (!canRun.value || !networkId.value || !network.value || busy.value) return;
  busy.value = true;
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
      });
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
      });
      if (result.value.outcome.verdict === 'feasible') {
        const archive = await apiV2.readRun(result.value.outcome.replay_run_id);
        if (archive.kind === 'steady') replay.value = archive.result;
      }
    }
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    busy.value = false;
  }
}

async function download(id: string, format: ExportFormat) {
  try {
    const blob = await apiV2.downloadRun(id, format);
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

function nominationLabel(id: string): string {
  if (id === 'nomination_jour') return nominationDisplayLabel('nomination-jour.scn');
  if (id === 'nomination_pointe') return nominationDisplayLabel('nomination-pointe.scn');
  return id;
}

onMounted(async () => {
  loadingCatalog.value = true;
  try {
    catalog.value = await apiV2.listNetworks();
    const requested = typeof route.query.network === 'string' ? route.query.network : undefined;
    if (typeof route.query.run === 'string') {
      const archive = await apiV2.readRun(route.query.run);
      networkId.value = archive.network_id;
      await selectNetwork(archive.network_id);
      if (archive.kind === 'nova') {
        studyKind.value = 'nomination';
        result.value = archive.result;
        if (archive.result.outcome.verdict === 'feasible') {
          const hydraulic = await apiV2.readRun(archive.result.outcome.replay_run_id);
          if (hydraulic.kind === 'steady') replay.value = hydraulic.result;
        }
      } else if (archive.kind === 'steady') {
        studyKind.value = 'steady';
        result.value = archive.result;
      }
    } else {
      networkId.value = requested ?? catalog.value.networks.find(item => item.recommended_demo)?.id ?? networkIds.value[0];
      if (networkId.value) await selectNetwork(networkId.value);
    }
  } catch (failure) {
    error.value = formatApiError(failure);
  } finally {
    loadingCatalog.value = false;
  }
});
</script>
