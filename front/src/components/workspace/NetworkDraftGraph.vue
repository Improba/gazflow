<template>
  <div class="draft-graph">
    <svg viewBox="0 0 760 378" aria-label="Graphe du brouillon réseau" role="group"
      :class="{ placing: placing && geographic }" @click="pickPosition">
      <defs>
        <pattern :id="grid" width="38" height="38" patternUnits="userSpaceOnUse">
          <path d="M38 0H0V38" fill="none" stroke="#304454" stroke-width="1" />
        </pattern>
      </defs>
      <rect x="14" y="12" width="732" height="341" rx="8" :fill="`url(#${grid})`" class="grid-background" />
      <g v-for="segment in segments" :key="segment.edge.id" role="button" tabindex="0"
        :aria-label="`Ouvrage ${segment.edge.id}, ${edgeLabel(segment.edge.kind)}, de ${segment.edge.from} à ${segment.edge.to}`"
        class="edge-item" :class="{ selected: selected?.type === 'edge' && selected.id === segment.edge.id }"
        @click.stop="emit('select', { type: 'edge', id: segment.edge.id })"
        @keydown.enter.prevent.stop="emit('select', { type: 'edge', id: segment.edge.id })"
        @keydown.space.prevent.stop="emit('select', { type: 'edge', id: segment.edge.id })">
        <title>{{ segment.edge.id }} · {{ segment.edge.from }} → {{ segment.edge.to }}</title>
        <path :d="segment.path" class="edge-hit" />
        <path :d="segment.path" class="edge-line" :class="{ device: segment.edge.kind !== 'pipe' }" />
        <circle v-if="segment.edge.kind !== 'pipe'" :cx="segment.x" :cy="segment.y" r="5" class="device-marker" />
        <text v-if="segments.length <= 40" :x="segment.x" :y="segment.y - 7" class="edge-label">{{ segment.edge.id }}</text>
      </g>
      <g v-for="node in visibleNodes" :key="node.id" role="button" tabindex="0"
        :aria-label="`Nœud ${node.id}`" class="node-item"
        :class="{ selected: selected?.type === 'node' && selected.id === node.id }"
        @click.stop="emit('select', { type: 'node', id: node.id })"
        @keydown.enter.prevent.stop="emit('select', { type: 'node', id: node.id })"
        @keydown.space.prevent.stop="emit('select', { type: 'node', id: node.id })">
        <circle :cx="node.x" :cy="node.y" r="13" class="node-hit" />
        <circle :cx="node.x" :cy="node.y" :r="refs.has(node.id) ? 7 : 6"
          class="node-marker" :class="{ reference: refs.has(node.id) }" />
        <text v-if="visibleNodes.length <= 80 || selected?.id === node.id"
          :x="node.x" :y="node.y - 12" class="node-label">{{ node.id }}</text>
      </g>
      <g v-if="geographic" class="coordinate-labels" aria-hidden="true">
        <text x="15" y="371">{{ locationLabel(extent.left, extent.bottom) }}</text>
        <text x="742" y="371" text-anchor="end">{{ locationLabel(extent.right, extent.top) }}</text>
      </g>
    </svg>
    <p v-if="geographic && missingCoordinates" class="text-caption q-mb-none q-mt-xs">
      {{ missingCoordinates }} {{ missingCoordinates === 1 ? 'nœud sans coordonnées' : 'nœuds sans coordonnées' }}.
      Les nœuds et leurs raccordements sont accessibles dans le schéma et l’inspecteur.
    </p>
  </div>
</template>

<script setup lang="ts">
import { computed, useId } from 'vue';
import { computeSchematicLayout } from 'src/utils/schematic';
import { edgeLabel, type Coordinates, type Network, type Target } from 'src/utils/networkRevision';

const props = defineProps<{
  network: Network;
  geographic: boolean;
  placing: boolean;
  selected?: Target;
  references: string[];
  layers: { nodes: boolean; pipes: boolean; equipment: boolean };
}>();
const emit = defineEmits<{
  select: [target: Target];
  place: [coordinates: Coordinates];
}>();

const grid = useId();
const box = { left: 36, top: 31, width: 688, height: 297 };
const refs = computed(() => new Set(props.references));

function usable(c: Coordinates | undefined): c is Coordinates {
  return c != null && Math.abs(c.longitude_deg) <= 180 && Math.abs(c.latitude_deg) <= 90;
}

function axis(values: number[], limit: number) {
  let min = limit;
  let max = -limit;
  for (const value of values) {
    min = Math.min(min, value);
    max = Math.max(max, value);
  }
  const pad = Math.max(0.001, (max - min) * .14);
  return min > max ? [-limit, limit] : [Math.max(-limit, min - pad), Math.min(limit, max + pad)];
}

const located = computed(() => props.network.nodes.flatMap(node => usable(node.coordinates)
  ? [{ id: node.id, coordinates: node.coordinates }] : []));
const missingCoordinates = computed(() => props.network.nodes.length - located.value.length);
const extent = computed(() => {
  const [left, right] = axis(located.value.map(node => node.coordinates.longitude_deg), 180);
  const [bottom, top] = axis(located.value.map(node => node.coordinates.latitude_deg), 90);
  return { left, right, bottom, top };
});
const positions = computed(() => {
  if (!props.geographic) {
    return computeSchematicLayout(props.network.nodes.map(node => ({
      id: node.id, x: Number.NaN, y: Number.NaN, pressure_fixed_bar: refs.value.has(node.id) ? 1 : null,
    })), props.network.edges).map(({ id, x, y }) => ({
      id, x: box.left + box.width * x / 100, y: box.top + box.height * y / 60,
    }));
  }
  const { left, right, bottom, top } = extent.value;
  return located.value.map(({ id, coordinates }) => ({
    id,
    x: box.left + box.width * (coordinates.longitude_deg - left) / (right - left),
    y: box.top + box.height * (top - coordinates.latitude_deg) / (top - bottom),
  }));
});
const visibleNodes = computed(() => props.layers.nodes ? positions.value : []);
const segments = computed(() => {
  const byId = new Map(positions.value.map(item => [item.id, item]));
  const parallel = new Map<string, Network['edges']>();
  for (const edge of props.network.edges) {
    if (edge.kind === 'pipe' ? !props.layers.pipes : !props.layers.equipment) continue;
    if (!byId.has(edge.from) || !byId.has(edge.to)) continue;
    const key = JSON.stringify([edge.from, edge.to].sort());
    const group = parallel.get(key) ?? [];
    group.push(edge);
    parallel.set(key, group);
  }
  return [...parallel.values()].flatMap(group => group.map((edge, index) => {
    const a = byId.get(edge.from)!;
    const b = byId.get(edge.to)!;
    const length = Math.hypot(b.x - a.x, b.y - a.y);
    const offset = (index - (group.length - 1) / 2) * 28 * (edge.from > edge.to ? -1 : 1);
    const cx = (a.x + b.x) / 2 + (length ? offset * (b.y - a.y) / length : 0);
    const cy = (a.y + b.y) / 2 - (length ? offset * (b.x - a.x) / length : 0);
    return {
      edge, x: (a.x + 2 * cx + b.x) / 4, y: (a.y + 2 * cy + b.y) / 4,
      path: `M${a.x},${a.y} Q${cx},${cy} ${b.x},${b.y}`,
    };
  }));
});
const locationLabel = (longitude: number, latitude: number) =>
  `Lon. ${longitude.toFixed(4)}° · lat. ${latitude.toFixed(4)}°`;

function pickPosition(event: MouseEvent) {
  if (!props.geographic || !props.placing) return;
  const svg = event.currentTarget as SVGSVGElement;
  const transform = svg.getScreenCTM();
  if (!transform) return;
  const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(transform.inverse());
  const x = (point.x - box.left) / box.width;
  const y = (point.y - box.top) / box.height;
  if (x < 0 || x > 1 || y < 0 || y > 1) return;
  const { left, right, top, bottom } = extent.value;
  emit('place', { longitude_deg: left + x * (right - left), latitude_deg: top - y * (top - bottom) });
}
</script>

<style scoped>
.draft-graph svg { display: block; width: 100%; min-height: 12rem; border-radius: .6rem; background: #14212c; }
.placing { cursor: crosshair; }
.node-item, .edge-item { cursor: pointer; outline: none; }
.grid-background { pointer-events: none; }
.node-hit, .edge-hit { fill: transparent; }
.edge-hit { stroke: transparent; stroke-width: 16; }
.edge-line { stroke: #91b9cd; stroke-width: 2; fill: none; }
.edge-line.device { stroke: #dfa966; stroke-dasharray: 6 3; }
.device-marker { fill: #dfa966; stroke: #14212c; stroke-width: 1.5; pointer-events: none; }
.node-marker { fill: #21384a; stroke: #bbdef5; stroke-width: 2; pointer-events: none; }
.node-marker.reference { stroke: #69e0c4; }
.edge-item:focus .edge-line, .edge-item.selected .edge-line,
.node-item:focus .node-marker, .node-item.selected .node-marker { stroke: #ffe083; stroke-width: 3; }
.node-label, .edge-label { pointer-events: none; text-anchor: middle; paint-order: stroke; }
.node-label { fill: #edf6fc; stroke: #14212c; stroke-width: 3; font-size: 13px; font-weight: 600; }
.edge-label { fill: #adbfcf; stroke: #14212c; stroke-width: 2.5; font-size: 11px; }
.coordinate-labels { fill: #bdcbd5; font-size: 11px; pointer-events: none; }
</style>
