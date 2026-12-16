<template>
  <div>
    <svg class="topology" viewBox="0 0 700 420" role="group" aria-label="Carte temporelle du réseau">
      <g v-for="link in links" :key="link.edge.id" role="button" tabindex="0"
        :class="['link', { highlighted: route.includes(link.edge.id) || selected?.kind !== 'node' && selected?.id === link.edge.id }]"
        :aria-label="`Ouvrage ${link.edge.id}`" @click="pickEdge(link.edge)"
        @keydown.enter.prevent="pickEdge(link.edge)" @keydown.space.prevent="pickEdge(link.edge)">
        <title>{{ edgeLabel(link.edge) }}</title>
        <path :d="link.path" class="edge-hit" />
        <path :d="link.path" class="edge-shape" />
        <text v-if="network.edges.length < 20 || selected?.id === link.edge.id" :x="link.mid.x"
          :y="link.mid.y - 7" text-anchor="middle">{{ link.edge.id }}</text>
      </g>
      <g v-for="node in nodes" :key="node.id" role="button" tabindex="0" class="node"
        :aria-label="`Nœud ${node.id}`" @click="pickNode(node.id)"
        @keydown.enter.prevent="pickNode(node.id)" @keydown.space.prevent="pickNode(node.id)">
        <title>{{ label(node.id) }}</title>
        <circle :cx="node.x" :cy="node.y" r="13" class="node-hit" />
        <circle :cx="node.x" :cy="node.y" :r="selected?.kind === 'node' && selected.id === node.id ? 8 : 5"
          :class="tone(node.id)" />
        <text v-if="network.nodes.length < 45 || selected?.id === node.id"
          :x="node.x" :y="node.y + 20" text-anchor="middle">{{ node.id }}</text>
      </g>
    </svg>
    <div class="q-mt-xs text-caption text-grey-4">
      {{ geographic ? 'Projection des coordonnées du réseau' : 'Disposition topologique' }} ·
      <span class="legend pressure">pression publiée</span> · <span class="legend violation">borne dépassée</span> ·
      <span class="legend missing">indisponible</span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { TransientStep } from 'src/services/apiV2';
import { computeSchematicLayout } from 'src/utils/schematic';
import type { AnalysisNetwork, ObjectRef } from 'src/utils/transientAnalysis';
import { number } from 'src/utils/transientComparison';

const props = defineProps<{
  network: AnalysisNetwork; step?: TransientStep; selected?: ObjectRef; route: string[];
}>();
const emit = defineEmits<{ selection: [value: ObjectRef] }>();
const geographic = computed(() => props.network.nodes.length > 0 && props.network.nodes.every(node => !!node.coordinates));
const nodes = computed(() => computeSchematicLayout(props.network.nodes.map(node => ({
  id: node.id, x: node.coordinates?.longitude_deg ?? NaN, y: -(node.coordinates?.latitude_deg ?? NaN),
  pressure_fixed_bar: node.kind === 'entry' ? 0 : null,
})), props.network.edges).map(node => ({ ...node, x: node.x * 7, y: node.y * 7 })));
const links = computed(() => {
  const lookup = new Map(nodes.value.map(node => [node.id, node]));
  const byLink = new Map<string, AnalysisNetwork['edges']>();
  for (const edge of props.network.edges) {
    const endpoints = JSON.stringify([edge.from, edge.to].sort());
    const group = byLink.get(endpoints) ?? [];
    group.push(edge);
    byLink.set(endpoints, group);
  }
  return [...byLink.values()].flatMap(group => group.flatMap((edge, index) => {
    const from = lookup.get(edge.from);
    const to = lookup.get(edge.to);
    if (!from || !to) return [];
    const direction = edge.from <= edge.to ? 1 : -1;
    const spread = (index - (group.length - 1) / 2) * direction * 38;
    const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
    const center = { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 };
    const control = {
      x: center.x + spread * (to.y - from.y) / length,
      y: center.y - spread * (to.x - from.x) / length,
    };
    return [{ edge, mid: { x: (center.x + control.x) / 2, y: (center.y + control.y) / 2 },
      path: `M${from.x} ${from.y} Q${control.x} ${control.y} ${to.x} ${to.y}` }];
  }));
});
const bounds = computed(() => new Map(props.network.nodes.map(node => [node.id, node.pressure_bounds_pa_abs])));
function tone(id: string) {
  const pressure = props.step?.pressure_pa_abs[id];
  const limit = bounds.value.get(id);
  if (pressure == null) return 'missing';
  if ((limit?.min != null && pressure < limit.min) || (limit?.max != null && pressure > limit.max)) return 'violation';
  return 'pressure';
}
function label(id: string) {
  const p = props.step?.pressure_pa_abs[id];
  return p == null ? `${id} · Pression indisponible` : `${id} · ${number(p)} Pa abs`;
}
function edgeLabel(edge: AnalysisNetwork['edges'][number]) {
  const flow = props.step?.outlet_mass_flow_kg_s[edge.id];
  const hydraulic = flow == null ? 'Débit indisponible' : `Débit sortant ${number(flow)} kg/s`;
  return `${edge.id} · ${edge.from} → ${edge.to} · ${hydraulic}`;
}
function pickNode(id: string) { emit('selection', { kind: 'node', id }); }
function pickEdge(edge: AnalysisNetwork['edges'][number]) {
  emit('selection', { kind: edge.kind === 'compressor_station' ? 'station' : 'edge', id: edge.id });
}
</script>

<style scoped>
.topology { display: block; width: 100%; max-height: 34rem; background: #19242d; border: 1px solid #354854; border-radius: .4rem; }
.topology text { fill: #d3e1e9; font: 11px Roboto, sans-serif; paint-order: stroke; stroke: #19242d; stroke-width: 3; }
.topology .link, .topology .node { cursor: pointer; }
.topology .link:focus .edge-shape, .topology .link.highlighted .edge-shape { fill: none; stroke: #e4e89a; stroke-width: 3; }
.topology .node:focus .node-hit { stroke: #e4e89a; }
.edge-hit { fill: none; stroke: transparent; stroke-width: 15; }
.edge-shape { fill: none; stroke: #90b4c6; stroke-width: 2; }
.node-hit { fill: transparent; }
.pressure { fill: #76ddf4; color: #76ddf4; }
.violation { fill: #ff9a87; color: #ff9a87; }
.missing { fill: #b7c5cf; color: #b7c5cf; }
.legend::before { content: '● '; }
</style>
