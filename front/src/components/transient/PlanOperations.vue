<template>
  <div class="q-gutter-sm">
    <div class="row q-gutter-sm">
      <q-btn flat no-caps color="cyan-3" icon="add" :label="`Ajouter une commande · ${label}`"
        :disable="disabled || !stations.length" @click="addStation" />
      <q-btn flat no-caps color="cyan-3" icon="add" :label="`Ajouter une indisponibilité · ${label}`"
        :disable="disabled || !actuators.length" @click="addOutage" />
    </div>
    <div v-for="(row, index) in commands" :key="index" class="operation-fields">
      <q-select :model-value="row.station" :options="stations.map(edge => edge.id)" :label="`Station · ${label}`"
        dense dark outlined :disable="disabled" @update:model-value="station => selectStation(row, station)" />
      <q-input v-model.number="row.time_s" :min="floor" :max="duration - 1" type="number" step="1"
        :label="`Instant de commande · ${label}`" suffix="s" dense dark outlined :disable="disabled" />
      <q-select :model-value="row.control.command" :options="commandOptions(row.station)"
        emit-value map-options :label="`Commande · ${label}`" dense dark outlined :disable="disabled"
        @update:model-value="command => changeCommand(row, command)" />
      <template v-if="row.control.command === 'in_service'">
        <q-select v-model="row.control.configuration_id" :options="configurationIds(row.station)" :label="`Configuration · ${label}`"
          dense dark outlined :disable="disabled" />
        <q-select :model-value="row.control.setpoint.quantity" :options="setpoints" emit-value map-options
          :label="`Type de consigne · ${label}`" dense dark outlined :disable="disabled"
          @update:model-value="quantity => setType(row, quantity)" />
        <q-input :model-value="displayedValue(row)" type="number" step="any" :label="`Consigne · ${label}`"
          :suffix="row.control.setpoint.quantity === 'outlet_pressure_pa_abs' ? 'bar abs' : row.control.setpoint.quantity === 'inlet_mass_flow_kg_s' ? 'kg/s' : undefined"
          dense dark outlined :disable="disabled" @update:model-value="value => setValue(row, Number(value))" />
      </template>
      <q-btn flat round dense icon="delete_outline" :aria-label="`Retirer la commande ${index + 1} · ${label}`"
        :disable="disabled" @click="commands.splice(index, 1)" />
    </div>
    <div v-for="(row, index) in outages" :key="index" class="operation-fields">
      <q-select v-model="row.element" :options="actuators.map(edge => edge.id)" :label="`Ouvrage indisponible · ${label}`"
        dense dark outlined :disable="disabled" />
      <q-input v-model.number="row.from_s" type="number" :min="floor" :max="duration - 1" step="1"
        :label="`Début d’indisponibilité · ${label}`" suffix="s" dense dark outlined :disable="disabled" />
      <q-input v-model.number="row.until_s" type="number" :min="floor + 1" :max="duration" step="1"
        :label="`Fin d’indisponibilité · ${label}`" suffix="s" dense dark outlined :disable="disabled" />
      <q-btn flat round dense icon="delete_outline" :aria-label="`Retirer l’indisponibilité ${index + 1} · ${label}`"
        :disable="disabled" @click="outages.splice(index, 1)" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { NetworkDocument } from 'src/services/apiV2';
import type { Change, Outage } from 'src/utils/transportPlan';
const props = defineProps<{
  label: string; network: NetworkDocument['network']; floor: number; duration: number; disabled?: boolean;
}>();
const commands = defineModel<Change[]>('commands', { required: true });
const outages = defineModel<Outage[]>('outages', { required: true });
const stations = computed(() => props.network.edges.filter(edge => edge.kind === 'compressor_station'));
const actuators = computed(() => props.network.edges.filter(edge => edge.kind !== 'pipe'));
const setpoints = [
  { label: 'Pression de sortie', value: 'outlet_pressure_pa_abs' },
  { label: 'Débit massique entrant', value: 'inlet_mass_flow_kg_s' },
  { label: 'Rapport de compression', value: 'pressure_ratio' },
] as const;
type Setpoint = typeof setpoints[number]['value'];
const configurationIds = (station: string) => stations.value.find(item => item.id === station)?.equipment?.configurations.map(config => config.id) ?? [];
function commandOptions(station: string) {
  return [
    { label: 'Arrêt', value: 'stopped' },
    { label: 'Dérivation', value: 'forced_bypass' },
    ...configurationIds(station).length ? [{ label: 'Configuration manuelle', value: 'in_service' }] : [],
  ];
}
function addStation() {
  const edge = stations.value[0];
  if (edge) commands.value.push({ station: edge.id, time_s: props.floor, control: { command: 'stopped' } });
}
function addOutage() {
  const edge = actuators.value[0];
  if (edge) outages.value.push({ element: edge.id, from_s: props.floor, until_s: Math.min(props.floor + 3600, props.duration) });
}
function selectStation(row: Change, station: string) {
  row.station = station;
  row.control = { command: 'stopped' };
}
function changeCommand(row: Change, command: 'stopped' | 'forced_bypass' | 'in_service') {
  row.control = command === 'in_service'
    ? { command, configuration_id: configurationIds(row.station)[0] ?? '', setpoint: { quantity: 'pressure_ratio', value: 1 } }
    : { command };
}
function setType(row: Change, quantity: Setpoint) {
  if (row.control.command === 'in_service') row.control.setpoint = { quantity, value: quantity === 'pressure_ratio' ? 1 : 0 };
}
function displayedValue(row: Change) {
  if (row.control.command !== 'in_service') return undefined;
  const target = row.control.setpoint;
  return target.quantity === 'outlet_pressure_pa_abs' ? target.value / 1e5 : target.value;
}
function setValue(row: Change, value: number) {
  if (row.control.command === 'in_service') {
    row.control.setpoint.value = row.control.setpoint.quantity === 'outlet_pressure_pa_abs' ? value * 1e5 : value;
  }
}
</script>

<style scoped>
.operation-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr)); gap: .55rem; padding: .5rem; border: 1px solid #3b505b; border-radius: .45rem; }
</style>
