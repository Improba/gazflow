<template>
  <q-card flat bordered class="bg-dark text-grey-2">
    <q-card-section class="row justify-between items-start q-gutter-y-md">
      <div class="col-12 col-sm">
        <h2 class="text-h6 q-my-none">Comparer les pressions</h2>
        <p class="text-caption text-grey-4 q-mb-none">Courbes aux sorties publiées · écart calculé aux seuls instants communs.</p>
      </div>
      <div class="col-12 col-sm-4 q-gutter-xs">
        <q-select v-if="nodes.length" v-model="node" :options="nodes" label="Nœud observé" dark outlined dense />
        <q-btn flat dense no-caps color="cyan-3" icon="download" label="Exporter le rapport comparatif" @click="downloadReport" />
      </div>
    </q-card-section>

    <q-card-section v-if="!sameNetwork" class="q-pt-none">
      Les révisions de réseau diffèrent. Comparaison point par point indisponible.
    </q-card-section>
    <q-card-section v-else-if="!nodes.length" class="q-pt-none">
      Aucun nœud ne dispose de pressions publiées dans les deux variantes.
    </q-card-section>
    <q-card-section v-else-if="rows.length" class="q-pt-none">
      <div class="chart-legend">
        <span><i class="swatch reference-color"></i> Référence</span>
        <span><i class="swatch variant-color"></i> Variante</span>
        <span class="text-grey-4">Pression en Pa absolus</span>
      </div>
      <svg viewBox="0 0 760 235" role="img" aria-label="Pressions publiées des deux variantes sur le même axe de temps" class="chart">
        <line v-for="t in yTicks" :key="t" :y1="y(t)" :y2="y(t)" :x1="88" :x2="736" class="chart-grid" />
        <text v-for="t in yTicks" :key="`y-${t}`" :x="82" :y="y(t) + 4" text-anchor="end">{{ number(t) }}</text>
        <text v-for="(t, i) in xTicks" :key="`x-${t}`" :x="x(t)" y="218"
          :text-anchor="i === 0 ? 'start' : i === xTicks.length - 1 ? 'end' : 'middle'">{{ elapsed(t) }}</text>
        <path v-for="(path, index) in paths.reference" :key="`a-${index}`" :d="path" class="reference-color" />
        <path v-for="(path, index) in paths.variant" :key="`b-${index}`" :d="path" class="variant-color" />
        <template v-if="current">
          <line :x1="x(current.time)" :x2="x(current.time)" :y1="18" :y2="193" class="chart-cursor" />
          <circle v-if="current.reference != null" :cx="x(current.time)" :cy="y(current.reference)" r="5" class="reference-color" />
          <circle v-if="current.variant != null" :cx="x(current.time)" :cy="y(current.variant)" r="5" class="variant-color" />
        </template>
      </svg>
      <q-slider v-if="rows.length > 1" v-model="index" :min="0" :max="rows.length - 1" :step="1"
        aria-label="Instant du curseur de pression" color="cyan-3" dark />
      <dl v-if="current" class="chart-values q-mt-none" aria-live="polite">
        <div><dt>Instant du curseur</dt><dd>{{ elapsed(current.time) }}</dd></div>
        <div><dt>Référence</dt><dd>{{ pressureLabel(current.reference) }}</dd></div>
        <div><dt>Variante</dt><dd>{{ pressureLabel(current.variant) }}</dd></div>
        <div><dt>Écart variante − référence</dt><dd>{{ pressureLabel(current.difference, 'Pa') }}</dd></div>
      </dl>
      <p v-if="worst?.difference != null" class="q-mb-none text-caption text-grey-4">
        Écart maximal en valeur absolue de {{ number(Math.abs(worst.difference)) }} Pa à {{ elapsed(worst.time) }}<template
          v-if="worst.time >= 3600"> ({{ number(worst.time) }} s écoulées)</template>.
        {{ commonCount }} instants comparables.
      </p>
      <p v-else class="q-mb-none text-caption text-grey-4">Aucun instant publié en commun pour ce nœud.</p>
    </q-card-section>

    <q-card-section v-if="differences" class="q-pt-none">
      <q-expansion-item dense label="Entrées comparées" icon="tune" dark>
        <ul v-if="differences.length" class="q-my-xs q-pl-lg text-caption text-grey-4">
          <li v-for="(difference, i) in differences" :key="i">{{ difference }}</li>
        </ul>
        <div v-else-if="sameNetwork" class="q-pa-sm text-caption text-grey-4">Entrées identiques pour les deux calculs.</div>
        <div v-else class="q-pa-sm text-caption text-grey-4">La révision du réseau a changé.</div>
      </q-expansion-item>
    </q-card-section>

    <q-separator dark />
    <q-card-section v-if="extremaDifference" class="q-pb-none">
      <div class="text-subtitle2">Écart des extrema nodaux avant réduction</div>
      <div class="text-body2">
        Minimum : {{ number(extremaDifference.min) }} Pa · maximum : {{ number(extremaDifference.max) }} Pa.
      </div>
      <div class="text-caption text-grey-4">
        Variante moins référence. Les extrema peuvent se produire sur des nœuds ou à des instants différents.
      </div>
    </q-card-section>
    <q-card-section class="row q-col-gutter-lg">
      <TransientSummary title="Référence" :run="reference" class="col-12 col-lg-6" />
      <TransientSummary title="Variante" :run="variant" class="col-12 col-lg-6" />
    </q-card-section>
  </q-card>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import TransientSummary from './TransientSummary.vue';
import { comparisonReport } from '../utils/transientAnalysis';
import { downloadBlob } from '../utils/downloadBlob';
import {
  alignPressure, comparisonNodes, elapsed, maxPressureDifference, nodalExtremaDifference, number, pressurePoints,
  pressureComparisonReport, type ComparisonRun,
} from '../utils/transientComparison';

const props = defineProps<{ reference: ComparisonRun; variant: ComparisonRun; differences?: string[] }>();
const extremaDifference = computed(() => nodalExtremaDifference(props.reference, props.variant));
const sameNetwork = computed(() => props.reference.networkHash === props.variant.networkHash);
const nodes = computed(() => sameNetwork.value ? comparisonNodes(props.reference, props.variant) : []);
const node = ref<string>();
const index = ref(0);
watch(nodes, options => {
  if (node.value && options.includes(node.value)) return;
  const preferred = props.reference.summary?.accepted.node_pressure_pa_abs.max?.location;
  node.value = preferred && typeof preferred !== 'string' && 'node' in preferred && options.includes(preferred.node)
    ? preferred.node : options[0];
}, { immediate: true });

const points = computed(() => ({
  reference: node.value ? pressurePoints(props.reference.steps, node.value) : [],
  variant: node.value ? pressurePoints(props.variant.steps, node.value) : [],
}));
const rows = computed(() => alignPressure(points.value.reference, points.value.variant));
const worst = computed(() => maxPressureDifference(rows.value));
const commonCount = computed(() => rows.value.filter(row => row.difference != null).length);
watch(rows, next => {
  index.value = worst.value ? next.indexOf(worst.value) : Math.max(0, next.length - 1);
}, { immediate: true });
const current = computed(() => rows.value[index.value]);

const rightEdge = computed(() => Math.max(
  props.reference.requestedEnd ?? 0, props.variant.requestedEnd ?? 0,
  rows.value.at(-1)?.time ?? 0, 1,
));
const extents = computed(() => {
  let min = Infinity;
  let max = -Infinity;
  for (const series of [points.value.reference, points.value.variant]) {
    for (const { value } of series) {
      if (value == null) continue;
      min = Math.min(min, value);
      max = Math.max(max, value);
    }
  }
  if (!Number.isFinite(min)) return { min: 0, max: 1 };
  const padding = Math.max(1, (max - min) * .08);
  return { min: min - padding, max: max + padding };
});
const xTicks = computed(() => [0, rightEdge.value / 2, rightEdge.value]);
const yTicks = computed(() => {
  const { min, max } = extents.value;
  return [min, (min + max) / 2, max];
});
const x = (time: number) => 88 + 648 * time / rightEdge.value;
const y = (value: number) => 193 - 175 * (value - extents.value.min) / (extents.value.max - extents.value.min);

function segments(series: ReturnType<typeof pressurePoints>): string[] {
  const lines: string[] = [];
  let open = false;
  for (const point of series) {
    if (point.value == null) {
      open = false;
      continue;
    }
    const coords = `${x(point.time).toFixed(2)},${y(point.value).toFixed(2)}`;
    if (open) lines[lines.length - 1] += ` L${coords}`;
    else lines.push(`M${coords} l0.01,0`);
    open = true;
  }
  return lines;
}
const paths = computed(() => ({
  reference: segments(points.value.reference), variant: segments(points.value.variant),
}));

function downloadReport() {
  const snapshot = {
    ...comparisonReport(props.reference, props.variant, props.differences),
    pressure_comparison: pressureComparisonReport(sameNetwork.value ? node.value : undefined, rows.value),
  };
  const blob = new Blob([JSON.stringify(snapshot, null, 2)], { type: 'application/json' });
  downloadBlob(blob, `${props.reference.runId}-${props.variant.runId}-comparaison.json`);
}

function pressureLabel(value: number | null, unit = 'Pa abs'): string {
  return value == null ? 'Non publiée' : `${number(value)} ${unit}`;
}
</script>

<style scoped>
.chart { display: block; width: 100%; max-height: 23rem; background: #182126; border: 1px solid #35444d; border-radius: .5rem; }
.chart text { fill: #adc0c8; font: 12px Roboto, sans-serif; }
.chart-grid { stroke: #35444d; }
.chart-cursor { stroke: #d3dae0; stroke-dasharray: 4 4; }
.chart path { fill: none; stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; vector-effect: non-scaling-stroke; }
.reference-color { color: #76ddf4; stroke: currentColor; fill: currentColor; }
.variant-color { color: #ffce76; stroke: currentColor; fill: currentColor; }
.chart-legend { display: flex; flex-wrap: wrap; gap: .4rem 1rem; font-size: .8rem; margin-bottom: .6rem; }
.swatch { display: inline-block; vertical-align: middle; width: 1.1rem; height: 2px; margin-right: .25rem; background: currentColor; }
.chart-values { display: grid; grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr)); gap: .5rem 1rem; }
.chart-values dt { color: #b0bec5; font-size: .8rem; }
.chart-values dd { margin: 0; font-variant-numeric: tabular-nums; }
</style>
