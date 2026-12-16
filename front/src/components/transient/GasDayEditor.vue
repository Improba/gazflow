<template>
  <div class="q-gutter-sm">
    <q-toggle :model-value="!!modelValue" label="Journée gazière datée" :disable="disabled" dark
      @update:model-value="toggle" />
    <template v-if="modelValue">
      <div class="gas-day-fields">
        <q-input :model-value="modelValue.date" type="date" label="Date de début" stack-label
          dense dark outlined :disable="disabled" @update:model-value="value => edit({ date: String(value ?? '') })" />
        <q-input :model-value="modelValue.cutoff" type="time" label="Heure de début locale" stack-label
          dense dark outlined :disable="disabled" @update:model-value="value => edit({ cutoff: String(value ?? '') })" />
        <q-input :model-value="modelValue.zone" label="Fuseau IANA" placeholder="Europe/Paris"
          dense dark outlined :disable="disabled" @update:model-value="value => edit({ zone: String(value ?? '').trim() })" />
        <q-select v-if="choices.start.length > 1" :model-value="modelValue.startOffset"
          :options="choices.start" label="Décalage UTC du début" dense dark outlined :disable="disabled"
          @update:model-value="startOffset => emit('update:modelValue', { ...modelValue!, startOffset })" />
        <q-select v-if="choices.end.length > 1" :model-value="modelValue.endOffset"
          :options="choices.end" label="Décalage UTC de la fin" dense dark outlined :disable="disabled"
          @update:model-value="endOffset => emit('update:modelValue', { ...modelValue!, endOffset })" />
      </div>
      <p v-if="period" class="text-caption q-mb-none">
        Début {{ period.origin.start_utc }} · Durée physique {{ elapsed(period.duration) }}
      </p>
      <p v-if="error" class="text-caption text-amber-3 q-mb-none" role="status">{{ error }}</p>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { gasDayBounds, gasDayPeriod, localCandidates, type GasDay } from 'src/utils/gasDay';
import { elapsed } from 'src/utils/transientComparison';
const props = defineProps<{ modelValue?: GasDay; disabled?: boolean }>();
const emit = defineEmits<{ 'update:modelValue': [value: GasDay | undefined] }>();
const evaluated = computed(() => {
  if (!props.modelValue) return {};
  try { return { period: gasDayPeriod(props.modelValue) }; } catch (failure) {
    return { error: failure instanceof Error ? failure.message : String(failure) };
  }
});
const period = computed(() => evaluated.value.period);
const error = computed(() => evaluated.value.error);
const choices = computed(() => {
  const day = props.modelValue;
  if (day) {
    try {
      const { start, end } = gasDayBounds(day);
      return {
        start: localCandidates(start, day.zone).map(item => item.offset),
        end: localCandidates(end, day.zone).map(item => item.offset),
      };
    } catch { /* The period preview already reports invalid inputs. */ }
  }
  return { start: [], end: [] };
});
function edit(changes: Partial<GasDay>) {
  if (props.modelValue) emit('update:modelValue', {
    ...props.modelValue, startOffset: undefined, endOffset: undefined, ...changes,
  });
}
function toggle(enabled: boolean) {
  emit('update:modelValue', enabled ? {
    date: '', cutoff: '06:00', zone: Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC',
  } : undefined);
}
</script>

<style scoped>
.gas-day-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(12rem, 1fr)); gap: .55rem; }
</style>
