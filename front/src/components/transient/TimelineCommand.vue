<template>
  <div class="timeline-fields">
    <q-select :model-value="modelValue.element" :options="elements.map(item => item.id)" :label="`Ouvrage · ${label}`"
      dense outlined dark :disable="disabled" @update:model-value="element => emit('update:modelValue', { element, kind: 'close' })" />
    <q-select :model-value="modelValue.kind" :options="actions" emit-value map-options :label="`Action · ${label}`"
      dense outlined dark :disable="disabled || !actions.length"
      @update:model-value="kind => emit('update:modelValue', { element: modelValue.element, kind })" />
    <q-input v-if="modelValue.kind === 'pressure' || modelValue.kind === 'capacity'"
      :model-value="modelValue.value" type="number" step="any" :label="`Consigne · ${label}`"
      :suffix="modelValue.kind === 'pressure' ? 'bar abs' : 'Cv'" dense outlined dark :disable="disabled"
      @update:model-value="value => emit('update:modelValue', { ...modelValue, value: value === '' || value == null ? undefined : Number(value) })" />
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { NetworkDocument } from 'src/services/apiV2';
import { actionOptions, type CommandDraft } from 'src/utils/transientSchedule';
const props = defineProps<{
  modelValue: CommandDraft;
  network: NetworkDocument['network'];
  label: string;
  conditional?: boolean;
  disabled?: boolean;
}>();
const emit = defineEmits<{ 'update:modelValue': [value: CommandDraft] }>();
const elements = computed(() => props.network.edges.filter(edge => edge.kind !== 'pipe'));
const actions = computed(() => actionOptions(elements.value.find(edge => edge.id === props.modelValue.element)?.kind, !!props.conditional));
</script>

<style scoped>
.timeline-fields { display: grid; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); gap: .5rem; }
</style>
