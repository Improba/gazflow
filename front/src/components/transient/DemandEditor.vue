<template>
  <q-card-section class="row q-col-gutter-md">
    <div class="col-12"><h3 class="text-subtitle1 q-my-none">Demande au cours de la journée</h3></div>
    <q-select v-model="draft.demandNode" :options="demandNodes" label="Nœud de soutirage" clearable dark outlined
      class="col-12 col-sm-6" :disable="disabled || !demandNodes.length"
      @update:model-value="seedDemand" />
    <q-select v-if="draft.demandNode" v-model="draft.mode" :options="demandModes" label="Transitions"
      emit-value map-options dark outlined class="col-12 col-sm-6" :disable="disabled" />
    <template v-if="draft.demandNode">
      <div class="col-12 demand-grid">
        <div v-for="(point, index) in draft.points" :key="index" class="demand-row">
          <q-input v-model.number="point.time" type="number" label="Temps écoulé" suffix="s"
            :aria-label="`Temps écoulé de la consigne ${index + 1}`"
            min="0" :max="duration" step="any" dark outlined dense :disable="disabled || index === 0" />
          <q-input v-model.number="point.flow" type="number" label="Demande" suffix="kg/s"
            :aria-label="`Demande de la consigne ${index + 1}`" min="0" step="any" dark outlined dense :disable="disabled" />
          <q-btn flat round icon="remove_circle_outline" type="button" :disable="disabled || index === 0"
            :aria-label="`Retirer la consigne ${index + 1}`" @click="draft.points.splice(index, 1)" />
        </div>
        <q-btn flat color="cyan-3" icon="add" label="Ajouter une consigne" type="button"
          :disable="disabled" @click="addDemand" />
      </div>
      <p v-if="draft.mode === 'centered'" class="col-12 text-caption text-grey-4 q-mb-none">
        Le changement est réparti sur 5 min avant et 5 min après l’instant saisi.
      </p>
    </template>
  </q-card-section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { ActiveDayDraft } from 'src/utils/activeDay';
import { demandModes } from 'src/utils/transientDemand';

const props = defineProps<{ nodeIds: string[]; duration: number; disabled: boolean }>();
const draft = defineModel<ActiveDayDraft>({ required: true });
const demandNodes = computed(() => props.nodeIds.filter(node => node !== draft.value.pressureNode));

function seedDemand(node: string | null) {
  if (node && !draft.value.points.length) draft.value.points = [{ time: 0, flow: '' }];
}

function addDemand() {
  const previous = draft.value.points.at(-1);
  if (!previous) return;
  const time = typeof previous.time === 'number' && previous.time + 3600 < props.duration
    ? previous.time + 3600 : '';
  draft.value.points.push({ time, flow: previous.flow });
}
</script>

<style scoped>
.demand-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 28rem), 1fr));
  gap: .6rem 1.5rem;
}
.demand-row {
  display: grid;
  grid-template-columns: minmax(0, .7fr) minmax(0, 1.3fr) auto;
  align-items: center;
  gap: .5rem;
}
.demand-grid > button { justify-self: start; }
@media (max-width: 480px) {
  .demand-row { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto; gap: .25rem; }
}
</style>
