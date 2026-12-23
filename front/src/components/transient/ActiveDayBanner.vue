<template>
  <q-banner class="demo-banner"
    :data-run="run.runId" :data-status="run.status" :data-count="run.acceptedCount">
    <strong>{{ day.campaign }} · {{ day.label }}</strong>
    <div v-if="day.candidate" class="text-caption">Réglage {{ day.candidate }}</div>
    <div v-if="day.refinedSolver" class="text-caption" data-testid="b14-refined-solver">
      Précision renforcée · tolérance relative 1e-10. Les critères du banc restent les mêmes.
    </div>
    <div v-if="recovered" data-testid="b14-replay-identified" class="text-caption">
      Variante retrouvée dans le fichier de consignes vérifié.
      <div>{{ day.description }}</div>
      <div v-for="speed in day.stationSpeeds" :key="speed.id">
        {{ speed.id }} · Consigne horaire de {{ speed.machine }} de
        {{ daySpeedRpm(Math.min(...speed.hourlyPerS)) }} à {{ daySpeedRpm(Math.max(...speed.hourlyPerS)) }} tr/min.
      </div>
      Fichier SHA-256 <code>{{ day.fileDigest }}</code>
    </div>
    <div v-if="run.steps.length">
      {{ run.steps.at(-1)?.time_s === 86400 ? 'Stock final' : 'Dernier stock connu' }}
      de {{ number(run.steps[run.steps.length - 1].linepack_kg) }} kg.
    </div>
    <div v-else class="text-body2">
      Aucun état publié pour {{ run.runId }}. Stock et comparaison indisponibles.
    </div>
    <ul v-if="issues.length" role="alert" class="text-amber-3 q-my-xs q-pl-md">
      <li v-for="issue in issues" :key="issue">{{ issue }}</li>
    </ul>
    <div v-if="run.steps.length" class="text-caption">
      <template v-if="day.campaign === 'B14'">Le premier banc, avant correction du diagnostic initial, a refusé les neuf études. </template>
      Comparer le diagnostic de départ, le stock et les limites internes des conduites avec le rapport du banc correspondant.
    </div>
  </q-banner>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { activeDayIssues, daySpeedRpm, type ActiveDay } from 'src/utils/activeDay';
import { number, type ComparisonRun } from 'src/utils/transientComparison';

const props = defineProps<{ day: ActiveDay; run: ComparisonRun; recovered: boolean }>();
const issues = computed(() => activeDayIssues(props.day, props.run));
</script>

<style scoped>
.demo-banner { background: #243137; border-inline-start: 2px solid #546e7a; }
</style>
