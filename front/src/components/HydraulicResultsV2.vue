<template>
  <div class="q-gutter-md">
    <q-markup-table v-if="Object.keys(pressure).length" flat bordered dense dark>
      <thead>
        <tr>
          <th class="text-left">Nœud</th>
          <th class="text-right">Pression (bar abs)</th>
          <th v-if="temperature" class="text-right">Température (K)</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(value, id) in pressure" :key="id">
          <td>{{ id }}</td>
          <td class="text-right">{{ format(value / 1e5) }}</td>
          <td v-if="temperature" class="text-right">{{ format(temperature[id]) }}</td>
        </tr>
      </tbody>
    </q-markup-table>
    <q-expansion-item v-if="Object.keys(modes ?? {}).length" label="Modes des organes" icon="settings">
      <q-list dark dense separator>
        <q-item v-for="(organ, id) in modes" :key="id">
          <q-item-section>{{ id }}</q-item-section>
          <q-item-section side>{{ describe(organ.mode) }}</q-item-section>
        </q-item>
      </q-list>
    </q-expansion-item>
    <q-expansion-item v-for="(station, id) in stations" :key="id" :label="`Station ${id} · ${station.mode}`"
      icon="compress">
      <div class="q-px-md q-pb-sm">Équation active {{ station.active_equation }}</div>
      <div v-if="station.discharge_temperature_k != null" class="q-px-md q-pb-sm">
        Température de refoulement {{ format(station.discharge_temperature_k) }} K
      </div>
      <q-markup-table v-if="station.margins.length" flat bordered dense dark>
        <thead><tr><th class="text-left">Limite</th><th>Sujet</th><th class="text-right">Marge</th></tr></thead>
        <tbody>
          <tr v-for="(margin, i) in station.margins" :key="i">
            <td>{{ margin.equation }}</td><td>{{ margin.subject }}</td>
            <td class="text-right">{{ format(margin.value_si) }} {{ margin.unit }}</td>
          </tr>
        </tbody>
      </q-markup-table>
    </q-expansion-item>
    <q-expansion-item v-if="energy && Object.keys(energy).length" label="Puissance du gaz (W)" icon="bolt">
      <q-list dark dense separator>
        <q-item v-for="(value, id) in energy" :key="id">
          <q-item-section>{{ id }}</q-item-section><q-item-section side>{{ format(value) }}</q-item-section>
        </q-item>
      </q-list>
    </q-expansion-item>
  </div>
</template>

<script setup lang="ts">
import type { SteadyValues } from 'src/services/apiV2';

defineProps<{
  pressure: Record<string, number>;
  temperature?: Record<string, number>;
  energy?: Record<string, number>;
  modes?: SteadyValues['element_modes'];
  stations?: SteadyValues['compressor_stations'];
}>();

const numberFormat = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });

function format(value: number | undefined): string {
  return value == null ? 'Indisponible' : numberFormat.format(value);
}

function describe(value: string | Record<string, never>): string {
  return typeof value === 'string' ? value : JSON.stringify(value);
}
</script>
