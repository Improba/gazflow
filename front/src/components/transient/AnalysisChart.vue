<template>
  <div>
    <div v-if="series.length > 1" class="legend">
      <span v-for="(line, index) in series" :key="line.name" :style="{ color: palette[index % palette.length] }">
        <span aria-hidden="true">{{ line.style === 'dots' ? '•' : line.style === 'dashed' ? '╌' : '━' }}</span>
        {{ line.name }}
      </span>
    </div>
    <svg v-if="domain" viewBox="0 0 740 270" class="analysis-chart" role="group" :aria-label="label">
      <text x="12" y="19">{{ yLabel }}</text>
      <g v-for="n in 5" :key="n">
        <line x1="88" x2="720" :y1="y(yTick(n))" :y2="y(yTick(n))" class="grid" />
        <text x="82" :y="y(yTick(n)) + 4" text-anchor="end">{{ number(yTick(n)) }}</text>
        <text :x="x(xTick(n))" y="241" :text-anchor="n === 1 ? 'start' : n === 5 ? 'end' : 'middle'">{{ number(xTick(n)) }}</text>
      </g>
      <text x="720" y="261" text-anchor="end">{{ xLabel }}</text>
      <g v-for="(line, index) in series" :key="line.name" :style="{ color: palette[index % palette.length] }">
        <path v-if="line.style !== 'dots'" :d="paths[index]" :class="{ dashed: line.style === 'dashed' }" />
        <template v-for="(point, i) in markers(line.points)" :key="i">
          <circle :cx="x(point.x)" :cy="y(point.y)" :r="point.time != null && point.time === selectedTime ? 5 : 2.8"
            :tabindex="point.time == null ? undefined : 0" :role="point.time == null ? undefined : 'button'"
            :aria-label="pointLabel(line.name, point)"
            @click="pick(point.time)" @keydown.enter.prevent="pick(point.time)" @keydown.space.prevent="pick(point.time)">
            <title>{{ pointLabel(line.name, point) }}</title>
          </circle>
        </template>
      </g>
    </svg>
    <p v-else class="text-caption text-grey-4 q-my-sm">Aucun couple de valeurs publié pour cette sélection.</p>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { ChartPoint, ChartSeries } from 'src/utils/transientAnalysis';
import { elapsed, number } from 'src/utils/transientComparison';

const props = defineProps<{ series: ChartSeries[]; label: string; xLabel: string; yLabel: string; selectedTime?: number }>();
const emit = defineEmits<{ time: [value: number] }>();
const palette = ['#76ddf4', '#e4e89a', '#f4a9cc', '#ffbd7f', '#9dc3ff'];
type Point = ChartPoint & { y: number };
const finite = (point: ChartPoint): point is Point => Number.isFinite(point.x) && point.y != null && Number.isFinite(point.y);
const domain = computed(() => {
  let left = Infinity, right = -Infinity, bottom = Infinity, top = -Infinity;
  for (const line of props.series) for (const point of line.points) {
    if (!finite(point)) continue;
    left = Math.min(left, point.x); right = Math.max(right, point.x);
    bottom = Math.min(bottom, point.y); top = Math.max(top, point.y);
  }
  if (!Number.isFinite(left)) return undefined;
  const x = Math.max(Math.abs(right - left) * .04, left === right ? Math.max(Math.abs(left) * .04, .01) : 0);
  const y = Math.max(Math.abs(top - bottom) * .04, bottom === top ? Math.max(Math.abs(top) * .04, .01) : 0);
  return { left: left - x, right: right + x, bottom: bottom - y, top: top + y };
});
function x(value: number) {
  const d = domain.value!;
  return 88 + (value - d.left) * 632 / (d.right - d.left);
}
function y(value: number) {
  const d = domain.value!;
  return 222 - (value - d.bottom) * 190 / (d.top - d.bottom);
}
function xTick(index: number) { return domain.value!.left + (index - 1) * (domain.value!.right - domain.value!.left) / 4; }
function yTick(index: number) { return domain.value!.bottom + (index - 1) * (domain.value!.top - domain.value!.bottom) / 4; }
const paths = computed(() => {
  if (!domain.value) return [];
  return props.series.map(line => {
    let open = false;
    return line.points.map(point => {
      if (!finite(point)) { open = false; return ''; }
      const coordinates = `${open ? 'L' : 'M'}${x(point.x).toFixed(2)},${y(point.y).toFixed(2)}`;
      open = true;
      return coordinates;
    }).join(' ');
  });
});
function markers(points: readonly ChartPoint[]) {
  const stride = Math.max(1, Math.ceil(points.length / 200));
  return points.filter((point, index): point is Point => finite(point) && (
    index % stride === 0 || index === points.length - 1 || (point.time != null && point.time === props.selectedTime)
  ));
}
function pointLabel(name: string, point: Point) {
  return [name, point.label, `${number(point.x)} / ${number(point.y)}`, point.time == null ? '' : elapsed(point.time)]
    .filter(Boolean).join(' · ');
}
function pick(time?: number) { if (time !== undefined) emit('time', time); }
</script>

<style scoped>
.analysis-chart { display: block; width: 100%; max-height: 32rem; background: #19242d; border: 1px solid #354854; border-radius: .4rem; }
.analysis-chart text { fill: #c9d6dd; font: 12px Roboto, sans-serif; }
.analysis-chart .grid { stroke: #3a4b57; }
.analysis-chart path { fill: none; stroke: currentColor; stroke-width: 2; }
.analysis-chart path.dashed { stroke-dasharray: 6 4; }
.analysis-chart circle { fill: currentColor; }
.analysis-chart circle[role="button"] { cursor: pointer; }
.analysis-chart circle:focus { outline: none; stroke: #fff; stroke-width: 2; }
.legend { display: flex; flex-wrap: wrap; gap: .5rem 1rem; margin-block: .4rem; font-size: .82rem; }
</style>
