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
    <q-expansion-item v-if="massFlow && normalFlow && Object.keys(massFlow).length"
      :label="outlet ? 'Débits côté sortie des ouvrages' : 'Débits des ouvrages'" icon="swap_horiz">
      <div v-if="reference" class="q-px-md q-pb-sm text-caption">
        Référence du volume normal {{ format(reference.pressure_pa) }} Pa abs et {{ format(reference.temperature_k) }} K
      </div>
      <q-markup-table flat bordered dense dark>
        <thead><tr>
          <th class="text-left">Ouvrage</th>
          <th class="text-right">Débit (kg/s)</th>
          <th class="text-right">Débit normal (m³/s)</th>
        </tr></thead>
        <tbody>
          <tr v-for="(value, id) in massFlow" :key="id">
            <td>{{ id }}</td><td class="text-right">{{ format(value) }}</td>
            <td class="text-right">{{ format(normalFlow[id]) }}</td>
          </tr>
        </tbody>
      </q-markup-table>
    </q-expansion-item>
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
      <div v-if="station.simplified_point" class="q-px-md q-pb-sm">
        {{ station.simplified_point.kind === 'free' ? 'Modèle libre · puissance réversible' : 'Modèle générique · puissance à l’arbre' }}
        {{ format(station.simplified_point.shaft_power_w) }} W · rapport {{ format(station.simplified_point.pressure_ratio) }}
        · rendement {{ format(100 * station.simplified_point.adiabatic_efficiency) }} %
        <div class="text-caption">Sans modèle d’entraînement ni prélèvement de combustible.</div>
      </div>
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
    <q-expansion-item v-if="quality && Object.keys(quality).length" label="Qualité du gaz" icon="science">
      <q-markup-table flat bordered dense dark>
        <thead><tr>
          <th class="text-left">Nœud</th>
          <th class="text-right">H₂ (% molaire)</th>
          <th class="text-right">PCS (MJ/kg)</th>
          <th class="text-right">Wobbe (MJ/m³ de référence)</th>
        </tr></thead>
        <tbody>
          <tr v-for="(node, id) in quality" :key="id">
            <td>{{ id }}</td>
            <td class="text-right">{{ format(node.hydrogen_mole_fraction * 100) }}</td>
            <td class="text-right">{{ format(node.pcs_j_kg / 1e6) }}</td>
            <td class="text-right">{{ format(node.gross_wobbe_j_m3 == null ? undefined : node.gross_wobbe_j_m3 / 1e6) }}</td>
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
import type { NodeQuality, SteadyValues } from 'src/services/apiV2';

defineProps<{
  pressure: Record<string, number>;
  massFlow?: Record<string, number>;
  normalFlow?: Record<string, number>;
  reference?: { pressure_pa: number; temperature_k: number };
  outlet?: boolean;
  quality?: Record<string, NodeQuality>;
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
