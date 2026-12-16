<template>
  <q-card flat bordered class="bg-dark text-grey-2" role="region" aria-label="Analyse des résultats transitoires">
    <q-card-section class="analysis-title">
      <div>
        <h2 class="text-h6 q-my-none">Analyse des résultats</h2>
        <div class="text-caption text-grey-4">{{ run.steps.length }} sorties détaillées · {{ run.acceptedCount ?? 'nombre indisponible de' }} pas acceptés</div>
      </div>
      <q-select v-if="objects.length" v-model="selectedKey" :options="objects" emit-value map-options dense dark outlined
        label="Objet observé" class="object-picker" @update:model-value="key => select(byKey.get(key))" />
    </q-card-section>

    <q-card-section v-if="showMonitoring" class="q-pt-none">
      <q-banner dense :class="run.monitoring?.status === 'unresolved' ? 'bg-amber-10 text-amber-1' : 'bg-blue-grey-10 text-grey-2'"
        role="status" aria-label="Surveillance conditionnelle">
        <strong>{{ monitoringStatus }}</strong>
        <div v-if="run.monitoring">Portée limitée aux observations numériques sur les pas calculés et aux encadrements publiés.</div>
      </q-banner>
      <q-markup-table v-if="run.events?.length" flat bordered dense dark class="q-mt-sm" role="region" aria-label="Déclenchements observés">
        <thead><tr><th>Événement</th><th>Encadrement</th><th>Échéance de l’action</th><th>Tolérance</th></tr></thead>
        <tbody>
          <tr v-for="(event, i) in run.events" :key="i">
            <th scope="row">{{ event.event_id }}
              <small v-if="run.eventUnits?.[event.event_id]">{{ number(event.trigger_value) }} {{ run.eventUnits[event.event_id] }}</small>
            </th>
            <td>{{ elapsed(event.bracket_start_s) }} à {{ elapsed(event.trigger_time_s) }}</td>
            <td>
              <q-btn flat dense no-caps color="cyan-3" :label="elapsed(event.action_time_s)"
                :aria-label="`Voir l’action ${event.event_id}`" @click="viewEvent(event.event_id, event.action_time_s)" />
              <small v-if="event.action_time_s >= (acceptedEnd ?? Infinity)">Échéance en fin de calcul ou au-delà</small>
            </td>
            <td>{{ event.tolerance_met ? 'Respectée' : 'Dépassement observé' }}</td>
          </tr>
        </tbody>
      </q-markup-table>
    </q-card-section>

    <q-card-section class="q-pt-none">
      <h3 class="text-subtitle1 q-my-none">Contraintes et intervalles à examiner</h3>
      <q-markup-table v-if="constraints.length" flat bordered dense dark class="q-mt-sm" role="region" aria-label="Liste des contraintes">
        <thead><tr><th>Constat</th><th>Objet</th><th>Instant ou intervalle</th><th>Marge</th><th>Couverture</th></tr></thead>
        <tbody>
          <tr v-for="row in constraints" :key="row.key">
            <th scope="row">
              <strong :class="row.status === 'active' ? 'text-grey-3' : 'text-amber-3'">{{ statusLabel(row.status) }}</strong>
              <small>{{ row.label }}</small>
            </th>
            <td>{{ row.object?.id ?? 'Indisponible' }}</td>
            <td>
              <q-btn flat dense no-caps color="cyan-3" :label="intervalLabel(row.time, row.end)"
                :aria-label="`Examiner ${row.object?.id ?? row.label} à ${elapsed(row.time)}`" @click="focus(row.time, row.object)" />
              <small v-if="row.first != null && row.first !== row.time">Premier dépassement à {{ elapsed(row.first) }}</small>
            </td>
            <td>{{ row.margin == null ? 'Indisponible' : `${number(row.margin)} ${row.unit}` }}</td>
            <td>{{ sourceLabel(row.source) }}<small v-if="row.count">{{ row.count }} constat(s)</small></td>
          </tr>
        </tbody>
      </q-markup-table>
      <p v-else class="text-caption text-grey-4 q-my-xs">Aucun constat dans les observations disponibles.</p>
    </q-card-section>

    <q-separator dark />
    <q-card-section>
      <div class="analysis-title">
        <div>
          <h3 class="text-subtitle1 q-my-none">Instant des vues liées</h3>
          <div class="text-caption" aria-live="polite">
            {{ focusTime == null ? 'Aucun instant sélectionné' : elapsed(focusTime) }}
            <template v-if="focusTime != null && !step"> · Détail indisponible à cet instant</template>
          </div>
        </div>
        <q-btn v-if="focusTime != null && !step && run.steps.length" flat no-caps color="cyan-3"
          label="Revenir aux sorties publiées" @click="focus(run.steps[index]?.time_s ?? run.steps[0].time_s)" />
      </div>
      <q-slider v-if="run.steps.length > 1" :model-value="index" :min="0" :max="run.steps.length - 1" :step="1"
        aria-label="Instant publié des vues liées" label :label-value="elapsed(run.steps[index]?.time_s ?? 0)"
        color="cyan-3" dark @update:model-value="value => pickIndex(Number(value))" />
    </q-card-section>

    <q-tabs v-model="tab" dense align="left" active-color="cyan-3" indicator-color="cyan-3">
      <q-tab name="curve" label="Courbes XY" no-caps />
      <q-tab name="path" label="Profil par chemin" no-caps />
      <q-tab name="map" label="Carte temporelle" no-caps />
      <q-tab name="table" label="Table et groupes" no-caps />
      <q-tab name="machine" label="Trajectoire machine" no-caps />
    </q-tabs>
    <q-tab-panels v-model="tab" class="bg-dark text-grey-2" :animated="false">
      <q-tab-panel name="curve">
        <div class="analysis-controls">
          <q-select v-model="yMeasure" :options="yOptions" emit-value map-options label="Ordonnée"
            dense dark outlined :disable="!selected" />
          <q-select v-model="xMeasure" :options="xOptions" emit-value map-options label="Abscisse" dense dark outlined />
          <q-select v-if="xMeasure !== 'time'" v-model="xObject" :options="xObjects" label="Objet en abscisse" dense dark outlined />
        </div>
        <AnalysisChart :series="xySeries" label="Courbe XY aux sorties publiées"
          :x-label="xMeasure === 'time' ? 'Temps écoulé · s' : measures[xMeasure].unit"
          :y-label="yMeasure ? measures[yMeasure].unit : 'Ordonnée'" :selected-time="focusTime" @time="focus" />
        <p v-if="normalSelected && run.referenceConditions" class="text-caption text-grey-4 q-mb-none">
          Base normale {{ number(run.referenceConditions.temperature_k) }} K · {{ number(run.referenceConditions.pressure_pa) }} Pa abs.
        </p>
      </q-tab-panel>

      <q-tab-panel name="path">
        <template v-if="run.network">
          <div class="analysis-controls">
            <q-select v-model="startNode" :options="nodeIds" label="Départ du chemin" dense dark outlined />
            <q-select v-model="endNode" :options="nodeIds" label="Arrivée du chemin" dense dark outlined />
            <q-select v-model="pathMeasure" :options="pathMeasures" emit-value map-options label="Grandeur du profil" dense dark outlined />
          </div>
          <p v-if="route" class="text-caption text-grey-4 q-my-sm">
            {{ route.nodes.join(' → ') }} · {{ number(route.distances.at(-1) ?? 0) }} m de conduite cumulés.
            Chemin topologique choisi par nombre d’ouvrages. Valeurs nodales aux points restitués.
          </p>
          <p v-else class="text-caption text-amber-3 q-my-sm">Aucun chemin entre les nœuds sélectionnés.</p>
          <AnalysisChart :series="pathSeries" label="Profil sur le chemin à l’instant sélectionné"
            x-label="Longueur cumulée de conduite · m" :y-label="measures[pathMeasure].unit" />
          <q-markup-table v-if="route && step" flat bordered dense dark role="region" aria-label="Ouvrages du chemin" class="q-mt-sm">
            <thead><tr><th>Ouvrage</th><th>Parcours</th><th>Distance au départ</th></tr></thead>
            <tbody><tr v-for="(edge, i) in route.edges" :key="edge.id">
              <th scope="row"><q-btn flat dense no-caps color="cyan-3" :label="edge.id"
                @click="select({ kind: 'edge', id: edge.id })" /></th>
              <td>{{ route.nodes[i] }} → {{ route.nodes[i + 1] }}</td>
              <td>{{ number(route.distances[i]) }} m</td>
            </tr></tbody>
          </q-markup-table>
        </template>
        <p v-else class="q-my-none text-grey-4">Topologie de la révision calculée indisponible.</p>
      </q-tab-panel>

      <q-tab-panel name="map">
        <AnalysisTopology v-if="run.network" :network="run.network" :step="step" :selected="selected"
          :route="route?.edges.map(edge => edge.id) ?? []" @selection="select" />
        <p v-else class="q-my-none text-grey-4">Topologie de la révision calculée indisponible.</p>
      </q-tab-panel>

      <q-tab-panel name="table">
        <div class="analysis-controls">
          <q-select v-model="group" :options="objects" emit-value map-options multiple use-chips dense dark outlined
            label="Groupe d’objets" />
          <q-select v-model="columns" :options="measureOptions" emit-value map-options multiple use-chips dense dark outlined
            label="Colonnes de la table" />
        </div>
        <q-markup-table v-if="rows.length" flat bordered dense dark role="region" aria-label="Table des valeurs publiées">
          <thead><tr><th>Objet</th><th>Temps</th><th v-for="id in columns" :key="id">{{ measures[id].label }}<small>{{ measures[id].unit }}</small></th></tr></thead>
          <tbody><tr v-for="row in rows" :key="objectKey(row.object)">
            <th scope="row">
              <q-btn flat dense no-caps color="cyan-3" :label="row.object.id" @click="select(row.object)" />
            </th>
            <td>{{ elapsed(row.time) }}</td>
            <td v-for="id in columns" :key="id" :data-value="row.values[id]">{{ row.values[id] == null ? 'Indisponible' : number(row.values[id]!) }}</td>
          </tr></tbody>
        </q-markup-table>
        <p v-else class="text-caption text-grey-4 q-my-sm">Sélectionner un instant publié et un groupe d’objets.</p>
        <q-btn flat dense no-caps icon="download" color="cyan-3" label="Exporter la table CSV"
          :disable="!rows.length || !columns.length" @click="downloadTable" />
      </q-tab-panel>

      <q-tab-panel name="machine">
        <template v-if="machineOptions.length">
          <div class="analysis-controls">
            <q-select v-model="machineKey" :options="machineOptions" emit-value map-options label="Station, machine et étage" dense dark outlined />
          </div>
          <AnalysisChart :series="machines" label="Trajectoire de la machine aux sorties publiées et limites déclarées"
            x-label="Débit volumique réel à l’aspiration · m³/s" y-label="Travail massique adiabatique · J/kg"
            :selected-time="focusTime" @time="focus" />
          <div v-if="machinePoint" class="q-my-sm text-body2">
            {{ number(machinePoint.inlet_volume_flow_m3_s) }} m³/s · {{ number(machinePoint.head_j_kg) }} J/kg ·
            {{ number(machinePoint.speed_per_s) }} tr/s · {{ number(machinePoint.shaft_power_w) }} W
          </div>
          <p class="text-caption text-grey-4 q-mb-none">
            Les limites affichées sont les données déclarées de la machine sur la projection débit / travail.
            Les décisions de contrainte proviennent des marges du moteur.
          </p>
        </template>
        <p v-else class="text-grey-4 q-my-none">Aucun point détaillé de machine publié pour cette étude.</p>
      </q-tab-panel>
    </q-tab-panels>

    <q-expansion-item v-if="step" dense dark icon="table_rows" label="Détail hydraulique du pas sélectionné">
      <q-card-section><slot :step="step" /></q-card-section>
    </q-expansion-item>
  </q-card>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { analysisCsv, analysisRows, constraintRows, machineSeries, measureIds, measuredObjects, measures,
  objectKey, observedNumber, shortestPath, type ChartSeries, type ConstraintRow, type MeasureId, type ObjectRef } from 'src/utils/transientAnalysis';
import { downloadBlob } from 'src/utils/downloadBlob';
import { elapsed, number, type ComparisonRun } from 'src/utils/transientComparison';
import AnalysisChart from './AnalysisChart.vue';
import AnalysisTopology from './AnalysisTopology.vue';

const props = defineProps<{ run: ComparisonRun }>();
const tab = ref('curve');
const focusTime = ref<number>();
const index = ref(0);
const selectedKey = ref<string>();
const group = ref<string[]>([]);
const columns = ref<MeasureId[]>(['pressure', 'inlet', 'outlet']);
const yMeasure = ref<MeasureId>();
const xMeasure = ref<MeasureId | 'time'>('time');
const xObject = ref<string>();
const startNode = ref<string>();
const endNode = ref<string>();
const pathMeasure = ref<'pressure' | 'temperature'>('pressure');
const machineKey = ref<string>();

const available = computed(() => Object.fromEntries(measureIds.map(id => [id, measuredObjects(props.run.steps, id)])) as Record<MeasureId, string[]>);
const objects = computed(() => {
  const values = new Map<string, { label: string; value: string; object: ObjectRef }>();
  const add = (kind: ObjectRef['kind'], id: string) => {
    const object = { kind, id };
    const value = objectKey(object);
    const kindLabel = { node: 'Nœud', edge: 'Ouvrage', station: 'Station', network: 'Réseau' }[kind];
    values.set(value, { label: `${kindLabel} · ${id}`, value, object });
  };
  for (const id of measureIds) for (const value of available.value[id]) add(measures[id].kind, value);
  for (const node of props.run.network?.nodes ?? []) add('node', node.id);
  for (const edge of props.run.network?.edges ?? []) {
    add('edge', edge.id);
    if (edge.kind === 'compressor_station') add('station', edge.id);
  }
  return [...values.values()].sort((a, b) => a.label.localeCompare(b.label, 'fr'));
});
const byKey = computed(() => new Map(objects.value.map(row => [row.value, row.object])));
const selected = computed(() => selectedKey.value ? byKey.value.get(selectedKey.value) : undefined);
const step = computed(() => props.run.steps[index.value]?.time_s === focusTime.value ? props.run.steps[index.value] : undefined);
const constraints = computed(() => constraintRows(props.run));
const acceptedEnd = computed(() => props.run.summary?.last_accepted_time_s ?? props.run.lastAcceptedTime);
const showMonitoring = computed(() => props.run.monitoring != null || !!props.run.events?.length);
const monitoringStatus = computed(() => {
  if (props.run.monitoring?.status === 'unresolved') {
    return `Surveillance conditionnelle · ${props.run.monitoring.unresolved_intervals.length} intervalle(s) non résolu(s)`;
  }
  return props.run.monitoring ? 'Surveillance conditionnelle · couverture échantillonnée'
    : 'Déclenchements archivés · couverture de surveillance indisponible';
});
const measureOptions = measureIds.map(value => ({ value, label: measures[value].label }));
const yOptions = computed(() => measureOptions.filter(option => measures[option.value].kind === selected.value?.kind));
const xOptions = computed(() => [{ value: 'time', label: 'Temps écoulé' }, ...measureOptions.filter(option => available.value[option.value].length)]);
const xObjects = computed(() => xMeasure.value === 'time' ? [] : available.value[xMeasure.value]);
const pathMeasures = [{ label: 'Pression nodale absolue', value: 'pressure' }, { label: 'Température nodale', value: 'temperature' }];
const nodeIds = computed(() => props.run.network?.nodes.map(node => node.id) ?? []);
const route = computed(() => props.run.network && startNode.value && endNode.value
  ? shortestPath(props.run.network, startNode.value, endNode.value) : undefined);
const normalSelected = computed(() => [xMeasure.value, yMeasure.value].some(id => id === 'normalInlet' || id === 'normalOutlet'));
const xySeries = computed<ChartSeries[]>(() => {
  const y = yMeasure.value;
  const object = selected.value;
  const x = xMeasure.value;
  if (!y || !object) return [];
  return [{ name: object.id, points: props.run.steps.map(step => ({
    x: x === 'time' ? step.time_s : observedNumber(measures[x].read(step, xObject.value ?? '')) ?? NaN,
    y: observedNumber(measures[y].read(step, object.id)), time: step.time_s,
  })) }];
});
const pathSeries = computed<ChartSeries[]>(() => {
  const current = step.value;
  if (!route.value || !current) return [];
  return [{ name: measures[pathMeasure.value].label, points: route.value.nodes.map((id, i) => ({
    x: route.value!.distances[i], y: observedNumber(measures[pathMeasure.value].read(current, id)), label: id,
  })) }];
});
const rows = computed(() => step.value ? analysisRows(step.value,
  group.value.flatMap(key => byKey.value.has(key) ? [byKey.value.get(key)!] : []), columns.value) : []);
const machineOptions = computed(() => {
  const found = new Map<string, { value: string; label: string; station: string; id: string; stage: number }>();
  for (const step of props.run.steps) for (const [station, report] of Object.entries(step.compressor_stations ?? {})) {
    for (const point of report.machines ?? []) {
      const value = JSON.stringify([station, point.machine_id, point.stage]);
      found.set(value, { value, label: `${station} · ${point.machine_id} · étage ${point.stage}`, station, id: point.machine_id, stage: point.stage });
    }
  }
  return [...found.values()];
});
const machine = computed(() => machineOptions.value.find(item => item.value === machineKey.value));
const machines = computed(() => machine.value
  ? machineSeries(props.run, machine.value.station, machine.value.id, machine.value.stage) : []);
const machinePoint = computed(() => machine.value && step.value?.compressor_stations?.[machine.value.station]?.machines
  ?.find(item => item.machine_id === machine.value?.id && item.stage === machine.value?.stage));

watch(() => props.run.runId, () => {
  group.value = [];
  tab.value = 'curve';
  pickIndex(Math.max(0, props.run.steps.length - 1));
  select(objects.value.find(row => row.object.kind === 'node')?.object ?? objects.value[0]?.object);
}, { immediate: true });
watch(objects, options => {
  if (selected.value) return;
  select(options.find(row => row.object.kind === 'node')?.object ?? options[0]?.object);
});
watch(xObjects, items => {
  if (!items.includes(xObject.value ?? '')) xObject.value = items[0];
}, { immediate: true });
watch(nodeIds, ids => {
  if (!ids.includes(startNode.value ?? '')) startNode.value = ids[0];
  if (!ids.includes(endNode.value ?? '')) endNode.value = ids.at(-1);
}, { immediate: true });
watch(machineOptions, options => {
  if (!machine.value) machineKey.value = options[0]?.value;
}, { immediate: true });

function select(object?: ObjectRef) {
  selectedKey.value = object && objectKey(object);
  if (object && !yOptions.value.some(option => option.value === yMeasure.value)) yMeasure.value = yOptions.value[0]?.value;
  if (object && !group.value.includes(objectKey(object))) group.value = [...group.value, objectKey(object)];
}
function pickIndex(value: number) {
  index.value = value;
  focusTime.value = props.run.steps[value]?.time_s;
}
function focus(time: number, object?: ObjectRef) {
  focusTime.value = time;
  const found = props.run.steps.findIndex(step => step.time_s === time);
  if (found >= 0) index.value = found;
  if (object) select(object);
}
function viewEvent(id: string, time: number) {
  const edge = props.run.eventActions?.[id];
  focus(time, edge ? { kind: 'edge', id: edge } : undefined);
}
function statusLabel(status: ConstraintRow['status']) {
  return { violation: 'Dépassement', active: 'Butée active', unresolved: 'Intervalle non résolu' }[status];
}
function sourceLabel(source: ConstraintRow['source']) {
  return { published: 'Sorties publiées', accepted: 'Pas acceptés avant réduction', conditional: 'Surveillance conditionnelle' }[source];
}
function intervalLabel(time: number, end?: number) {
  return end == null ? elapsed(time) : `${elapsed(time)} à ${elapsed(end)}`;
}
function downloadTable() {
  const csv = analysisCsv(props.run, rows.value, columns.value);
  downloadBlob(new Blob([csv], { type: 'text/csv;charset=utf-8' }), `${props.run.runId}-table.csv`);
}
</script>

<style scoped>
.analysis-title { display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: .65rem; }
.object-picker { min-width: min(100%, 20rem); }
.analysis-controls { display: grid; grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr)); gap: .65rem; margin-bottom: .65rem; }
th, td { text-align: left; vertical-align: top; }
th small, td small { display: block; opacity: .8; }
</style>
