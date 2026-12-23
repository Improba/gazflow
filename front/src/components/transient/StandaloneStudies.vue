<template>
  <div class="standalone-studies">
    <q-card flat bordered class="bg-dark text-grey-2">
      <q-expansion-item label="Autonomie d’un réservoir" caption="Étude autonome de stock" icon="inventory_2" dark>
        <ReservoirStudy />
      </q-expansion-item>
    </q-card>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-expansion-item label="Fermeture sur une conduite isolée" caption="Vérifier la pression aval et le stock après une fermeture" icon="linear_scale" dark>
        <CharacteristicPipeStudy />
      </q-expansion-item>
    </q-card>

    <q-card flat bordered class="bg-dark text-grey-2">
      <q-expansion-item label="Décharge de cuve" caption="Comparer le temps de dépressurisation selon les échanges de chaleur" icon="thermostat" dark>
        <VesselStudy />
      </q-expansion-item>
      <q-separator dark />
      <q-expansion-item label="Onde de détente en tube isolé" caption="Banc azote · suivre la pression jusqu’au premier retour à la coupure" icon="sensors" dark>
        <TubeStudy />
      </q-expansion-item>
    </q-card>
  </div>
</template>

<script setup lang="ts">
import CharacteristicPipeStudy from 'src/components/transient/CharacteristicPipeStudy.vue';
import ReservoirStudy from 'src/components/transient/ReservoirStudy.vue';
import TubeStudy from 'src/components/transient/TubeStudy.vue';
import VesselStudy from 'src/components/transient/VesselStudy.vue';
</script>

<style scoped>
.standalone-studies > * + * { margin-top: 1rem; }
</style>
