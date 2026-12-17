<template>
  <section v-if="summary" class="study-outcome" :aria-label="summary.title">
    <p class="study-outcome__title">{{ summary.title }}</p>
    <dl class="study-outcome__lines">
      <div v-for="(line, index) in summary.lines" :key="index" class="study-outcome__line">
        <dt>{{ line.label }}</dt>
        <dd>
          {{ line.value }}
          <span v-if="line.detail" class="study-outcome__detail">{{ line.detail }}</span>
        </dd>
      </div>
    </dl>
    <p v-if="summary.limit" class="study-outcome__detail">{{ summary.limit }}</p>
  </section>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { outcomeLabel } from 'src/utils/outcomeLabel';

const props = defineProps<{ kind: string; result: unknown }>();
const summary = computed(() => outcomeLabel(props.kind, props.result));
</script>

<style scoped>
.study-outcome {
  margin-block-start: 0.75rem;
  overflow-wrap: anywhere;
}

.study-outcome__title {
  margin: 0;
  color: #53d8c6;
  font-weight: 600;
}

.study-outcome__lines {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(100%, 16rem), 1fr));
  gap: 0.5rem 1rem;
  margin: 0.5rem 0;
}

.study-outcome__line dt {
  font-size: 0.8125rem;
  font-weight: 600;
}

.study-outcome__line dd {
  margin: 0;
}

.study-outcome__detail {
  display: block;
  margin: 0;
  color: #c4cfda;
  font-size: 0.8125rem;
}
</style>
