<template>
  <aside class="overview" aria-label="Réseau sélectionné">
    <router-link :to="{ name: 'map', query: { network: document.network_id } }" class="network-open">
      <span>{{ document.network_id }}</span>
      <span class="open-label">Voir la carte <q-icon name="north_east" /></span>
    </router-link>
    <div v-if="diagram" class="diagram">
      <svg viewBox="0 0 360 172" role="img" :aria-label="'Schéma des connexions de ' + document.network_id">
        <g v-for="pipe in diagram.edges" :key="pipe.id">
          <path :d="pipe.d" stroke-width="1.8" stroke="#5b849e" fill="none" stroke-linecap="round" />
          <path v-if="pipe.station" :transform="pipe.station" d="M-5 -5L5 0L-5 5Z" fill="#f3bc75" stroke="#101c29" />
        </g>
        <circle v-for="node in diagram.nodes" :key="node.id" :cx="node.x" :cy="node.y" :r="node.kind === 'interior' ? 3 : 4.7"
          stroke="#102233" stroke-width="1.4" :fill="node.kind === 'entry' ? '#57dfc6' : node.kind === 'exit' ? '#97bfff' : '#9eb6c4'">
          <title>{{ node.id }}</title>
        </circle>
      </svg>
      <div class="legend"><span>Entrée</span><span>Sortie</span><span v-if="stationCount">Station</span></div>
    </div>
    <dl>
      <div><dt>Nœuds</dt><dd>{{ document.network.nodes.length }}</dd></div>
      <div><dt>Conduites</dt><dd>{{ pipeCount }}</dd></div>
      <div><dt>Stations</dt><dd>{{ stationCount }}</dd></div>
    </dl>
  </aside>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { NetworkDocument } from 'src/services/apiV2';
import { computeSchematicLayout } from 'src/utils/schematic';

const props = defineProps<{ document: NetworkDocument }>();
const pipeCount = computed(() => props.document.network.edges.filter(e => e.kind === 'pipe').length);
const stationCount = computed(() => props.document.network.edges.filter(e => e.kind === 'compressor_station').length);
const diagram = computed(() => {
  const net = props.document.network;
  // A full-size diagram is available in Carte. Never draw a truncated network here.
  if (!net.nodes.length || net.nodes.length > 50 || net.edges.length > 100) return undefined;
  const inputs = net.nodes.map(n => ({ id: n.id, x: n.coordinates?.longitude_deg ?? NaN, y: n.coordinates?.latitude_deg ?? NaN }));
  const points = computeSchematicLayout(inputs, net.edges);
  const x = points.map(n => n.x);
  const y = points.map(n => n.y);
  const scale = (value: number, values: number[], length: number) => {
    const min = Math.min(...values);
    const range = Math.max(...values) - min;
    return range ? 14 + (length - 28) * (value - min) / range : length / 2;
  };
  const nodes = points.map(p => ({ id: p.id, x: scale(p.x, x, 360), y: scale(p.y, y, 172),
    kind: net.nodes.find(n => n.id === p.id)?.kind }));
  const byId = new Map(nodes.map(n => [n.id, n]));
  const edges = net.edges.flatMap(edge => {
    const a = byId.get(edge.from);
    const b = byId.get(edge.to);
    if (!a || !b) return [];
    const direction = Math.atan2(b.y - a.y, b.x - a.x) * 180 / Math.PI;
    const midpoint = 'translate(' + ((a.x + b.x) / 2) + ' ' + ((a.y + b.y) / 2) + ') rotate(' + direction + ')';
    return [{ id: edge.id, d: 'M' + a.x + ' ' + a.y + 'L' + b.x + ' ' + b.y,
      station: edge.kind === 'compressor_station' ? midpoint : undefined }];
  });
  return edges.length === net.edges.length ? { nodes, edges } : undefined;
});
</script>

<style scoped>
.overview { overflow: hidden; border-radius: 12px; border: 1px solid var(--gf-rule); background: var(--gf-surface); }
.network-open { display: flex; gap: .75rem; align-items: center; justify-content: space-between; padding: 18px 20px; font-size: 17px; font-weight: 500; color: #eff7ff; text-decoration: none; overflow-wrap: anywhere; }
.open-label { white-space: nowrap; color: var(--gf-accent); font-size: 13px; font-weight: 500; }
.network-open:hover .open-label { text-decoration: underline; }
.diagram { border-block: 1px solid var(--gf-rule); padding: 10px 12px 13px; background-color: #101f2f; background-image: radial-gradient(#284056 1px, transparent 1px); background-size: 16px 16px; }
svg { width: 100%; max-height: 180px; display: block; }
.legend, dl { display: flex; justify-content: center; gap: 1rem; color: #b7c9dc; font-size: 12px; }
.legend span::before { content: ''; display: inline-block; width: 7px; height: 7px; border-radius: 50%; background: #57dfc6; margin-right: .4rem; }
.legend span:nth-child(2)::before { background: #97bfff; }
.legend span:nth-child(3)::before { border-radius: 0; background: #f3bc75; clip-path: polygon(0 0,100% 50%,0 100%); }
dl { margin: 0; padding: 15px 20px; gap: 0; text-align: center; }
dl > div { flex: 1; display: flex; flex-direction: column-reverse; gap: 2px; }
dl > div + div { border-left: 1px solid var(--gf-rule); }
dd { margin: 0; font-size: 20px; line-height: 1.15; font-weight: 500; color: #eff6fd; }
</style>
