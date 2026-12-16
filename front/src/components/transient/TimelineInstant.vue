<template>
  <div class="timeline-instant">
    <q-select v-if="(day || isCivil) && !fixed" :model-value="isCivil ? 'civil' : 'elapsed'"
      :options="clockModes" emit-value map-options dense dark outlined :disable="disabled"
      :label="`Horloge · ${label}`" @update:model-value="switchClock" />
    <q-input v-if="!isCivil" :model-value="elapsedValue" type="number" step="any"
      :label="label" suffix="s" :min="0" :max="duration" dense dark outlined :disable="disabled || fixed"
      @update:model-value="value => emit('update:modelValue', value === '' || value == null ? NaN : Number(value))" />
    <template v-else>
      <q-input :model-value="civil?.local" type="datetime-local" :label="label" stack-label
        dense dark outlined :disable="disabled" @update:model-value="value => setCivil(String(value ?? ''))" />
      <q-select v-if="candidates && candidates.length > 1" :model-value="civil?.offset"
        :options="candidates.map(item => item.offset)" :label="`Décalage UTC · ${label}`" dense dark outlined
        :disable="disabled" @update:model-value="offset => emit('update:modelValue', { local: civil?.local ?? '', offset })" />
      <div v-if="error" class="text-caption text-amber-3" role="status">{{ error }}</div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, watch } from 'vue';
import { localCandidates, type GasDay, type TimelineTime } from 'src/utils/gasDay';

const props = defineProps<{
  modelValue: TimelineTime; label: string; duration: number;
  day?: GasDay; disabled?: boolean; fixed?: boolean;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: TimelineTime] }>();
const clockModes = [{ label: 'Temps écoulé', value: 'elapsed' }, { label: 'Heure locale', value: 'civil' }];
const civil = computed(() => typeof props.modelValue === 'number' ? undefined : props.modelValue);
const elapsedValue = computed(() => typeof props.modelValue === 'number' && Number.isFinite(props.modelValue) ? props.modelValue : undefined);
const isCivil = computed(() => civil.value !== undefined);
const candidates = computed(() => {
  if (!props.day || !civil.value?.local) return undefined;
  try { return localCandidates(civil.value.local, props.day.zone); } catch { return undefined; }
});
const error = computed(() => {
  if (!props.day) return 'Définir la journée avant de saisir une heure locale.';
  if (candidates.value?.length === 0) return 'Cette heure locale est absente dans le fuseau choisi.';
  if ((candidates.value?.length ?? 0) > 1 && !civil.value?.offset) return 'Cette heure est répétée. Choisir le décalage UTC.';
  return '';
});
watch(() => props.day?.zone, () => {
  if (civil.value?.offset !== undefined) setCivil(civil.value.local);
});
function setCivil(local: string) {
  emit('update:modelValue', { local });
}
function switchClock(mode: 'elapsed' | 'civil') {
  if (mode === 'elapsed') emit('update:modelValue', NaN);
  else setCivil(props.day ? `${props.day.date}T${props.day.cutoff}` : '');
}
</script>

<style scoped>
.timeline-instant { display: grid; gap: .45rem; align-self: start; min-width: 10rem; }
</style>
