<template>
  <q-page class="q-pa-md contingency-page">
    <ScenarioContextBanner
      show-map-action
      :nomination-scenario-id="nominationScenarioId"
    />
    <q-card flat bordered class="bg-dark text-white">
      <q-card-section>
        <div class="text-h6">Analyse de contingence N-1</div>
        <div class="text-caption text-grey-5">
          L’analyse retire successivement chaque source, vanne ou compresseur. Les cas verts tiennent
          les seuils de pression et les cas rouges présentent une violation. Un cas reste non résolu
          si le calcul ne converge pas à la charge demandée.
        </div>
      </q-card-section>

      <q-banner
        v-if="networkStore.nodes.length === 0 && !networkStore.loading"
        dense
        rounded
        class="bg-orange-10 text-orange-2 q-mx-md q-mb-sm"
      >
        Aucun réseau chargé. Importez un jeu ou lancez la démo depuis le tableau de bord.
        <template #action>
          <q-btn flat color="white" label="Importer" :to="{ name: 'import' }" />
          <q-btn flat color="white" label="Tableau de bord" :to="{ name: 'dashboard' }" />
        </template>
      </q-banner>

      <q-banner
        v-else-if="simulateStore.scenarioStale && networkStore.nodes.length > 0"
        dense
        rounded
        class="bg-amber-10 text-amber-2 q-mx-md q-mb-sm"
      >
        Validez d'abord la tenue pression avant l'analyse N-1.
        <template #action>
          <q-btn flat color="white" label="Valider" :to="{ name: 'map' }" />
        </template>
      </q-banner>

      <q-card-section class="row q-col-gutter-md items-end">
        <div class="col-12 col-sm-4">
          <q-select
            v-model="scope"
            :options="scopeOptions"
            label="Périmètre"
            dense
            outlined
            dark
            emit-value
            map-options
          />
        </div>
        <div class="col-12 col-sm-3">
          <q-toggle
            v-model="contingencyStore.useWebSocket"
            label="Suivi en direct"
            color="primary"
            dark
          >
            <q-tooltip>Affiche la progression des cas et permet d'arrêter l'analyse.</q-tooltip>
          </q-toggle>
        </div>
        <div class="col-12 col-sm-auto">
          <q-btn
            color="primary"
            icon="play_arrow"
            label="Lancer l'analyse"
            :loading="contingencyStore.loading"
            :disable="launchDisabled"
            @click="runAnalysis"
          >
            <q-tooltip v-if="launchDisabledTooltip">{{ launchDisabledTooltip }}</q-tooltip>
          </q-btn>
        </div>
        <div v-if="contingencyStore.selectedCase" class="col-12 col-sm-auto">
          <q-btn
            color="secondary"
            icon="map"
            label="Voir sur la carte"
            :to="{ name: 'map' }"
          />
        </div>
        <div class="col-12 col-sm-auto">
          <q-btn
            color="negative"
            icon="stop"
            label="Arrêter"
            :disable="!contingencyStore.loading || !contingencyStore.useWebSocket"
            @click="contingencyStore.cancelContingency()"
          >
            <q-tooltip v-if="!contingencyStore.useWebSocket">
              Activez le suivi en direct pour pouvoir arrêter une analyse en cours.
            </q-tooltip>
          </q-btn>
        </div>
      </q-card-section>

      <q-card-section v-if="contingencyStore.loading">
        <div class="text-caption q-mb-xs">
          <template v-if="contingencyStore.totalCases > 0">
            Progression {{ contingencyStore.completedCases }}/{{ contingencyStore.totalCases }}
            ({{ contingencyStore.progressPct }}%)
          </template>
          <template v-else>
            Analyse en cours : un calcul de régime complet par cas.
            Activez « Suivi en direct » pour suivre les cas un par un et pouvoir arrêter.
          </template>
        </div>
        <q-linear-progress
          rounded
          stripe
          color="primary"
          track-color="grey-8"
          size="10px"
          :indeterminate="contingencyStore.totalCases === 0"
          :value="progressValue"
        />
      </q-card-section>

      <q-card-section v-if="report || sortedRows.length">
        <div v-if="report" class="row q-col-gutter-md q-mb-md">
          <div class="col-auto">
            <q-badge color="green-8" class="q-pa-sm">
              {{ greenCount }} cas verts
            </q-badge>
          </div>
          <div class="col-auto">
            <q-badge color="red-8" class="q-pa-sm">
              {{ redCount }} cas rouges
            </q-badge>
          </div>
          <div v-if="unresolvedCount > 0" class="col-auto">
            <q-badge color="amber-10" class="q-pa-sm">
              {{ unresolvedCount }} {{ unresolvedCount === 1 ? 'cas non résolu' : 'cas non résolus' }}
            </q-badge>
          </div>
          <div class="col-auto">
            <q-btn
              dense
              color="secondary"
              icon="table_chart"
              label="Exporter XLSX"
              :loading="exporting"
              :disable="exporting || contingencyStore.loading"
              @click="exportReport('xlsx')"
            />
          </div>
          <div class="col-auto">
            <q-btn
              dense
              color="secondary"
              icon="download"
              label="Exporter CSV"
              :loading="exporting"
              :disable="exporting || contingencyStore.loading"
              @click="exportReport('csv')"
            />
          </div>
          <div class="col-auto">
            <q-btn
              dense
              color="secondary"
              icon="timeline"
              label="Transitoire"
              :to="{ name: 'transient' }"
            />
          </div>
        </div>

        <q-table
          flat
          bordered
          dark
          :rows="sortedRows"
          :columns="columns"
          row-key="row_key"
          :pagination="{ rowsPerPage: 20 }"
          :row-class="rowClass"
          @row-click="onRowClick"
        >
          <template #body-cell-action="props">
            <q-td :props="props">
              {{ formatAction(props.row.action) }}
            </q-td>
          </template>
          <template #body-cell-converged="props">
            <q-td :props="props">
              <q-badge v-if="!props.row.converged" color="amber-10">Non résolu</q-badge>
              <q-badge v-else-if="props.row.is_red" color="red-8">Non tenu</q-badge>
              <q-badge v-else color="green-8">Tenu</q-badge>
            </q-td>
          </template>
          <template #body-cell-min_pressure_bar="props">
            <q-td :props="props">
              {{ props.row.min_pressure_bar?.toFixed(2) ?? 'n/d' }}
            </q-td>
          </template>
          <template #body-cell-violation_count="props">
            <q-td :props="props">
              {{ props.row.violation_count ?? 'n/d' }}
            </q-td>
          </template>
        </q-table>
      </q-card-section>

      <q-card-section v-if="contingencyStore.errorMessage" class="text-negative">
        {{ contingencyStore.errorMessage }}
      </q-card-section>

      <q-card-section v-else-if="!loading && !report" class="text-caption text-grey-5">
        <template v-if="networkStore.nodes.length === 0">
          Chargez un réseau puis lancez l'analyse N-1.
        </template>
        <template v-else-if="simulateStore.scenarioStale">
          Validez la nomination (bouton Valider) puis relancez l'analyse ici.
        </template>
        <template v-else>
          Choisissez le périmètre puis lancez l'analyse.
        </template>
      </q-card-section>
    </q-card>
  </q-page>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import { Notify } from 'quasar';
import {
  api,
  type ContingencyCase,
  type ContingencyAction,
  type ContingencyRequest,
  type ContingencyScope,
} from 'src/services/api';
import { useContingencyStore } from 'src/stores/contingency';
import { useEditorStore } from 'src/stores/editor';
import { useNetworkStore } from 'src/stores/network';
import { useNominationStore } from 'src/stores/nomination';
import { useSimulateStore } from 'src/stores/simulate';
import ScenarioContextBanner from 'src/components/ScenarioContextBanner.vue';
import { isGreenCase, isRedCase, isUnresolvedCase, violationsOf } from 'src/utils/contingencyViolations';
import { formatApiError } from 'src/utils/importError';

const networkStore = useNetworkStore();
const contingencyStore = useContingencyStore();
const simulateStore = useSimulateStore();
const editorStore = useEditorStore();
const nominationStore = useNominationStore();
const route = useRoute();

const scope = ref<ContingencyScope>('all');
const exporting = ref(false);
const nominationScenarioId = computed(() => {
  const raw = route.query.scenario_id;
  if (typeof raw === 'string' && raw.length > 0) return raw;
  if (Array.isArray(raw) && typeof raw[0] === 'string' && raw[0].length > 0) return raw[0];
  return null;
});
const report = computed(() => contingencyStore.report);
const loading = computed(() => contingencyStore.loading);
const progressValue = computed(() =>
  contingencyStore.totalCases > 0
    ? contingencyStore.completedCases / contingencyStore.totalCases
    : 0,
);

const launchDisabled = computed(
  () =>
    networkStore.nodes.length === 0
    || contingencyStore.loading
    || editorStore.dirty
    || editorStore.saving
    || simulateStore.scenarioStale,
);

const launchDisabledTooltip = computed(() => {
  if (networkStore.nodes.length === 0) {
    return 'Chargez un réseau avant de lancer l\'analyse N-1.';
  }
  if (contingencyStore.loading) {
    return 'Analyse N-1 en cours.';
  }
  if (editorStore.saving) {
    return 'Enregistrement du réseau en cours — patientez avant de lancer l\'analyse.';
  }
  if (editorStore.dirty) {
    return 'Modifications réseau non enregistrées — enregistrez ou annulez avant de lancer l\'analyse.';
  }
  if (simulateStore.scenarioStale) {
    return simulateStore.lastRunScenarioId
      ? 'Nomination modifiée depuis la dernière validation — relancez la simulation avant l\'analyse N-1.'
      : 'Validez d\'abord la nomination avant l\'analyse N-1.';
  }
  return '';
});

const scopeOptions = [
  { label: 'Tous les éléments', value: 'all' as const },
  { label: 'Sources uniquement', value: 'sources_only' as const },
];

const columns = [
  { name: 'element_id', label: 'Élément', field: 'element_id', align: 'left' as const, sortable: true },
  { name: 'action', label: 'Action', field: 'action', align: 'left' as const },
  { name: 'converged', label: 'Verdict', field: 'converged', align: 'center' as const },
  {
    name: 'min_pressure_bar',
    label: 'P min (bar)',
    field: 'min_pressure_bar',
    align: 'right' as const,
    sortable: true,
  },
  {
    name: 'violation_count',
    label: 'Violations',
    field: 'violation_count',
    align: 'right' as const,
    sortable: true,
  },
];

const unresolvedCount = computed(() => contingencyStore.results.filter(isUnresolvedCase).length);
const greenCount = computed(() => contingencyStore.results.filter(isGreenCase).length);
const redCount = computed(() => contingencyStore.results.filter(isRedCase).length);

const sortedRows = computed(() => {
  const source = contingencyStore.results;
  if (source.length === 0) return [];
  return [...source]
    .map((result) => {
      const resolved = !isUnresolvedCase(result);
      return {
        row_key: `${result.case.element_id}::${result.case.element_type}::${result.case.action}`,
        raw: result,
        element_id: result.case.element_id,
        action: result.case.action,
        converged: resolved,
        min_pressure_bar: resolved ? result.min_pressure_bar : null,
        violation_count: resolved ? violationsOf(result).length : null,
        is_red: isRedCase(result),
      };
    })
    .sort((a, b) => {
      if (a.converged !== b.converged) return a.converged ? 1 : -1;
      return (b.violation_count ?? 0) - (a.violation_count ?? 0);
    });
});

function casesMatch(a: ContingencyCase, b: ContingencyCase): boolean {
  return (
    a.element_id === b.element_id
    && a.element_type === b.element_type
    && a.action === b.action
  );
}

function rowClass(row: { converged: boolean; is_red: boolean; raw: { case: ContingencyCase } }) {
  const color = !row.converged ? 'unresolved' : row.is_red ? 'red' : 'green';
  const base = `contingency-row--${color}`;
  const selected =
    contingencyStore.selectedCase != null
    && casesMatch(contingencyStore.selectedCase.case, row.raw.case);
  return selected ? `${base} contingency-row--selected` : base;
}

function formatAction(action: ContingencyAction): string {
  switch (action) {
    case 'remove_pipe':
      return 'Retrait conduite';
    case 'close_valve':
      return 'Fermeture vanne';
    case 'close_pipe':
      return 'Fermeture conduite';
    case 'disable_source':
      return 'Source désactivée';
  }
}

async function runAnalysis() {
  try {
    const payload = buildContingencyPayload();
    const nextReport = await contingencyStore.runContingency(payload);
    const unresolved = nextReport.results.filter(isUnresolvedCase).length;
    const red = nextReport.results.filter(isRedCase).length;
    Notify.create({
      type: red === 0 && unresolved === 0 ? 'positive' : 'warning',
      message: `${nextReport.results.length} cas analysés, ${red} rouge(s), ${unresolved} non résolu(s)`,
    });
  } catch (err) {
    Notify.create({
      type: 'negative',
      message: formatApiError(err),
    });
  }
}

function buildContingencyPayload(): ContingencyRequest {
  const scenarioId =
    nominationScenarioId.value
    ?? nominationStore.activeId
    ?? simulateStore.activeScenarioId;
  if (scenarioId) {
    return { scope: scope.value, scenario_id: scenarioId };
  }
  return {
    scope: scope.value,
    demands: simulateStore.lastInputDemands(),
  };
}

function maybeAutoRunAnalysis() {
  if (
    contingencyStore.loading ||
    !nominationScenarioId.value ||
    networkStore.nodes.length === 0 ||
    editorStore.dirty ||
    editorStore.saving ||
    simulateStore.scenarioStale
  ) {
    return;
  }
  void runAnalysis();
}

async function syncNominationFromQuery(): Promise<void> {
  const id = nominationScenarioId.value;
  if (!id) {
    return;
  }
  if (networkStore.activeNetwork) {
    try {
      await nominationStore.load(networkStore.activeNetwork);
    } catch {
      // Le store notifie déjà ; on sélectionne quand même l'id pour aligner la barre de statut.
    }
  }
  nominationStore.selectById(id);
}

onMounted(() => {
  void syncNominationFromQuery().then(() => {
    maybeAutoRunAnalysis();
  });
});

watch(
  () => nominationScenarioId.value,
  (nextId, prevId) => {
    if (nextId && nextId !== prevId) {
      void syncNominationFromQuery().then(() => {
        maybeAutoRunAnalysis();
      });
    }
  },
);

watch(
  () => networkStore.nodes.length,
  (nextLen, prevLen) => {
    if (nextLen > 0 && prevLen === 0) {
      maybeAutoRunAnalysis();
    }
  },
);

function onRowClick(_evt: Event, row: { raw: { case: ContingencyCase } }) {
  const selected = contingencyStore.results.find((result) =>
    casesMatch(result.case, row.raw.case),
  );
  contingencyStore.selectCase(selected ?? null);
}

async function exportReport(format: 'xlsx' | 'csv') {
  exporting.value = true;
  try {
    const blob = await api.exportContingency(buildContingencyPayload(), format);
    const href = URL.createObjectURL(blob);
    const anchor = document.createElement('a');
    anchor.href = href;
    anchor.download = `contingency.${format}`;
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    URL.revokeObjectURL(href);
  } catch (err) {
    Notify.create({
      type: 'negative',
      message: formatApiError(err),
    });
  } finally {
    exporting.value = false;
  }
}
</script>

<style scoped>
.contingency-page {
  max-width: 1100px;
  margin: 0 auto;
}

:deep(.contingency-row--unresolved) {
  background: rgba(255, 160, 0, 0.15);
}

:deep(.contingency-row--red) {
  background: rgba(183, 28, 28, 0.18);
}

:deep(.contingency-row--green) {
  background: rgba(27, 94, 32, 0.14);
}

:deep(.contingency-row--selected) {
  outline: 2px solid rgba(255, 213, 79, 0.8);
}
</style>
