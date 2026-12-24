<template>
  <div
    class="viewer-root"
    :data-camera-height="Math.round(cameraHeightM)"
  >
    <div ref="canvasArea" class="canvas-area">
      <div ref="cesiumContainer" class="canvas-element cesium-container" />
      <div v-if="positioningWarningVisible" class="positioning-warning" aria-label="Positionnement cartographique approximatif">
        <q-icon name="warning_amber" color="warning" size="18px" />
        <q-tooltip anchor="bottom left" self="top left" class="bg-grey-10 text-white">
          <div class="positioning-warning-tooltip">
            <div class="text-weight-medium q-mb-xs">{{ positioningWarningTitle }}</div>
            {{ positioningWarningDetail }}
          </div>
        </q-tooltip>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onBeforeUnmount, watch } from 'vue';
import {
  Viewer,
  Entity,
  Cartesian2,
  Cartesian3,
  Color,
  ConstantProperty,
  type Polyline,
  PolylineCollection,
  PolylineGlowMaterialProperty,
  HeightReference,
  LabelStyle,
  VerticalOrigin,
  UrlTemplateImageryProvider,
  ScreenSpaceEventHandler,
  ScreenSpaceEventType,
  defined,
  Rectangle,
} from 'cesium';
import { cameraRectangleForNodes, nodeLonLat, schematicKmPerUnit, type GeoRectangle } from 'src/utils/mapCamera';
import { useNetworkStore } from 'src/stores/network';
import { useSimulateStore } from 'src/stores/simulate';
import { useEditorStore } from 'src/stores/editor';
import {
  createPrimitivePipeMaterial,
  pipeLineColor,
  useNetworkMapColors,
} from 'src/composables/useNetworkMapColors';
import { deficitSinkIds } from 'src/utils/novaDeficitSinks';
import { escapeHtml } from 'src/utils/escapeHtml';
import { buildPipeDescription } from 'src/utils/pipeDescription';
import {
  equipmentKindLabel,
  isEquipmentKind,
  regulatorModeLabel,
} from 'src/utils/equipmentLabels';
import {
  labelLodVisible,
  nodePointPixelSize,
  nodePointVisible,
  nodeStride,
  SMALL_NETWORK_LABEL_MAX_HEIGHT,
} from 'src/utils/mapLod';
import type { PipeDto } from 'src/stores/network';

const cesiumContainer = ref<HTMLElement>();
let viewer: Viewer | null = null;
let cameraChangedCb: (() => void) | null = null;
let pipeCollection: PolylineCollection | null = null;
const nodeEntities: Entity[] = [];
const nodeEntitiesById = new Map<string, Entity>();
const pipeEntitiesById = new Map<string, Entity>();
const pipePolylinesById = new Map<string, Polyline>();
const equipmentEntitiesById = new Map<string, Entity>();
const {
  pipeResultColorById,
  resetNodesToDefaultColor,
  updateNodePressureColors,
  applyNovaDeficitHighlights,
  updatePipeFlowColors,
  resetPipesToKindColor,
} = useNetworkMapColors({ nodeEntitiesById, pipeEntitiesById, pipePolylinesById });

const networkStore = useNetworkStore();
const simulateStore = useSimulateStore();
const editorStore = useEditorStore();
const cameraHeightM = ref(0);
const positioningWarningVisible = ref(false);
const positioningWarningTitle = ref('Positionnement cartographique approximatif');
const positioningWarningDetail = ref('');
const canvasArea = ref<HTMLElement>();
let resizeObserver: ResizeObserver | null = null;
let frameRetryTimers: number[] = [];
let clickHandler: ScreenSpaceEventHandler | null = null;
const PRIMITIVE_PIPE_THRESHOLD = 200;
const SELECTED_NODE_COLOR = Color.fromCssColorString('#FFD54F');
const SELECTED_PIPE_GLOW = Color.fromCssColorString('#FFD54F');
const CONTINGENCY_NODE_COLOR = Color.fromCssColorString('#FF5252');
// La carte affiche le réseau déjà placé dans le magasin par la page ; elle ne le charge pas.
const props = withDefaults(
  defineProps<{
    contingencyViolationNodeIds?: string[];
  }>(),
  {
    contingencyViolationNodeIds: () => [],
  },
);
const contingencyViolationSet = computed(
  () => new Set((props.contingencyViolationNodeIds ?? []).filter(Boolean)),
);
function addEquipmentMarker(pipe: PipeDto, lon: number, lat: number) {
  if (!viewer || !isEquipmentKind(pipe.kind)) return;
  const entity = viewer.entities.add({
    id: `equip:${pipe.id}`,
    position: Cartesian3.fromDegrees(lon, lat, 80),
    point: {
      pixelSize: 12,
      color: pipeLineColor(pipe.kind),
      outlineColor: Color.WHITE,
      outlineWidth: 2,
      heightReference: HeightReference.NONE,
    },
    label: {
      text: equipmentKindLabel(pipe.kind).split(' ')[0] ?? pipe.kind,
      font: '10px sans-serif',
      style: LabelStyle.FILL_AND_OUTLINE,
      outlineWidth: 2,
      verticalOrigin: VerticalOrigin.BOTTOM,
      pixelOffset: new Cartesian2(0, -14),
      showBackground: true,
      backgroundColor: Color.fromAlpha(Color.BLACK, 0.55),
    },
  });
  equipmentEntitiesById.set(pipe.id, entity);
}

function updateEquipmentStateLabels() {
  const states = simulateStore.equipmentStates;
  if (states.length === 0) return;
  for (const eq of states) {
    const entity = equipmentEntitiesById.get(eq.pipe_id);
    if (!entity?.label) continue;
    entity.label.text = new ConstantProperty(
      `${equipmentKindLabel(eq.kind).split(' ')[0]} · ${regulatorModeLabel(eq.mode)}`,
    );
  }
}

onMounted(() => {
  if (!cesiumContainer.value) return;

  viewer = new Viewer(cesiumContainer.value, {
    animation: false,
    timeline: false,
    baseLayerPicker: false,
    geocoder: false,
    homeButton: false,
    sceneModePicker: false,
    navigationHelpButton: false,
    fullscreenButton: false,
    infoBox: false,
    selectionIndicator: false,
    baseLayer: false,
    skyBox: false,
    contextOptions: {
      webgl: {
        alpha: true,
      },
    },
  });

  viewer.scene.backgroundColor = Color.BLACK;
  viewer.scene.globe.baseColor = Color.BLACK;
  if (viewer.scene.sun) viewer.scene.sun.show = false;
  if (viewer.scene.moon) viewer.scene.moon.show = false;
  if (viewer.scene.skyAtmosphere) viewer.scene.skyAtmosphere.show = false;

  try {
    const osm = new UrlTemplateImageryProvider({
      url: 'https://tile.openstreetmap.org/{z}/{x}/{y}.png',
      credit: 'Map tiles by OpenStreetMap, under ODbL. Data by OpenStreetMap, under ODbL.',
    });
    const baseLayer = viewer.imageryLayers.addImageryProvider(osm);
    // Palette sombre pour mettre en avant le réseau.
    baseLayer.brightness = 0.28;
    baseLayer.contrast = 1.15;
    baseLayer.saturation = 0.12;
    baseLayer.gamma = 0.85;
    baseLayer.alpha = 0.85;
  } catch (e) {
    console.warn('Failed to load OSM imagery', e);
  }

  renderNetwork();

  cameraChangedCb = () => updateNodeLod();
  viewer.camera.changed.addEventListener(cameraChangedCb);

  if (canvasArea.value) {
    resizeObserver = new ResizeObserver(() => {
      viewer?.resize();
      viewer?.scene.requestRender();
      updateNodeLod();
    });
    resizeObserver.observe(canvasArea.value);
  }

  setupClickInteractions();
});

function setupClickInteractions() {
  if (!viewer || clickHandler) return;

  clickHandler = new ScreenSpaceEventHandler(viewer.scene.canvas);
  // Un clic sur un nœud le sélectionne (par exemple pour inspecter un nœud déficitaire).
  clickHandler.setInputAction((movement: { position: Cartesian2 }) => {
    handleNodePick(movement.position);
  }, ScreenSpaceEventType.LEFT_CLICK);
}

function teardownClickInteractions() {
  clickHandler?.destroy();
  clickHandler = null;
}

function pickEntityId(screenPosition: Cartesian2): string {
  if (!viewer) return '';
  const picked = viewer.scene.pick(screenPosition);
  if (defined(picked) && picked.id) {
    const entity = picked.id as Entity;
    return typeof entity.id === 'string' ? entity.id : '';
  }
  return '';
}

// Sélection de nœud uniquement : la carte ne modifie pas le réseau.
function handleNodePick(screenPosition: Cartesian2) {
  const entityId = pickEntityId(screenPosition);
  if (entityId.startsWith('node:')) {
    editorStore.selectNode(entityId.slice(5));
    updateSelectionHighlight();
    return;
  }
  if (simulateStore.novaActive && entityId) {
    return;
  }
  editorStore.clearSelection();
  updateSelectionHighlight();
}

function updateSelectionHighlight() {
  for (const [nodeId, entity] of nodeEntitiesById.entries()) {
    if (!entity.point) continue;
    const selected = editorStore.selectedKind === 'node' && editorStore.selectedId === nodeId;
    const contingency = contingencyViolationSet.value.has(nodeId);
    entity.point.outlineColor = new ConstantProperty(selected
      ? SELECTED_NODE_COLOR
      : contingency
        ? CONTINGENCY_NODE_COLOR
        : Color.TRANSPARENT);
    entity.point.outlineWidth = new ConstantProperty(selected ? 3 : contingency ? 2.5 : 0);
  }

  for (const [pipeId, entity] of pipeEntitiesById.entries()) {
    if (!entity.polyline) continue;
    const selected = editorStore.selectedKind === 'pipe' && editorStore.selectedId === pipeId;
    const baseColor = selected
      ? SELECTED_PIPE_GLOW
      : (pipeResultColorById.get(pipeId) ??
        pipeLineColor(networkStore.pipes.find((pipe) => pipe.id === pipeId)?.kind ?? 'pipe'));
    entity.polyline.width = new ConstantProperty(selected ? 6 : Math.max(
      2,
      (networkStore.pipes.find((pipe) => pipe.id === pipeId)?.diameter_mm ?? 100) / 100,
    ));
    entity.polyline.material = new PolylineGlowMaterialProperty({
      glowPower: selected ? 0.45 : 0.2,
      color: baseColor,
    });
  }

  updateNodeLod();
  viewer?.scene.requestRender();
}

onBeforeUnmount(() => {
  teardownClickInteractions();
  resizeObserver?.disconnect();
  resizeObserver = null;
  clearFrameRetries();
  if (viewer && cameraChangedCb) {
    viewer.camera.changed.removeEventListener(cameraChangedCb);
  }
  pipeCollection = null;
  nodeEntities.length = 0;
  nodeEntitiesById.clear();
  pipeEntitiesById.clear();
  pipePolylinesById.clear();
  equipmentEntitiesById.clear();
  pipeResultColorById.clear();
  cameraChangedCb = null;
  viewer?.destroy();
  viewer = null;
});

// Le résultat porte aussi les vues NoVa (marges, glissements, diagnostics).
watch(
  () => simulateStore.result,
  () => {
    updateColors();
  },
);

watch(
  () => simulateStore.equipmentStates,
  () => {
    updateEquipmentStateLabels();
  },
  { deep: true },
);

watch(
  () => [networkStore.nodes, networkStore.pipes],
  () => {
    renderNetwork();
    updateSelectionHighlight();
  },
);

watch(
  () => [editorStore.selectedId, editorStore.selectedKind],
  () => {
    updateSelectionHighlight();
    // Vole vers le nœud sélectionné pour qu'il reste visible sur les grands réseaux
    // (ex. GasLib-582).
    flyToSelectedNode();
  },
);

watch(
  () => props.contingencyViolationNodeIds,
  () => {
    updateSelectionHighlight();
  },
  { deep: true },
);

function renderNetwork() {
  if (!viewer) return;
    const { nodes, pipes } = networkStore;
    const gpsExactCount = nodes.reduce(
      (count, node) => (node.lon != null && node.lat != null ? count + 1 : count),
      0,
    );
    const partialGpsCount = nodes.reduce(
      (count, node) =>
        node.lon != null && node.lat != null ? count : node.lon != null || node.lat != null ? count + 1 : count,
      0,
    );
    const approxCount = nodes.length - gpsExactCount;
    positioningWarningVisible.value = approxCount > 0;
    positioningWarningDetail.value =
      approxCount > 0
        ? [
            `${approxCount}/${nodes.length} nœud(s) sont placés via une projection locale depuis x/y.`,
            `${gpsExactCount}/${nodes.length} nœud(s) ont des coordonnées GPS exactes (lon/lat).`,
            partialGpsCount > 0
              ? `${partialGpsCount} nœud(s) ont une coordonnée GPS partielle (lon ou lat manquant).`
              : null,
            'Projection utilisee: repere local centre a 50N, 10E (approximation).',
          ]
            .filter((line): line is string => line != null)
            .join('\n')
        : '';
    viewer.entities.removeAll();
    if (pipeCollection) {
      viewer.scene.primitives.remove(pipeCollection);
      pipeCollection = null;
    }
    nodeEntities.length = 0;
    nodeEntitiesById.clear();
    pipeEntitiesById.clear();
    pipePolylinesById.clear();
    equipmentEntitiesById.clear();
    pipeResultColorById.clear();

    const nodeById = new Map(nodes.map((n) => [n.id, n] as const));
    const neighborsByNode = new Map<string, Set<string>>();
    for (const pipe of pipes) {
      if (!neighborsByNode.has(pipe.from)) neighborsByNode.set(pipe.from, new Set<string>());
      if (!neighborsByNode.has(pipe.to)) neighborsByNode.set(pipe.to, new Set<string>());
      neighborsByNode.get(pipe.from)!.add(pipe.to);
      neighborsByNode.get(pipe.to)!.add(pipe.from);
    }

    // Projection par défaut si pas de GPS (GasLib-11)
    // On centre sur l'Allemagne (50N, 10E) et on considère x,y en km
    const kmPerUnit = schematicKmPerUnit(nodes);
    const getPos = (n: (typeof nodes)[0]) => nodeLonLat(n, kmPerUnit);

    for (const node of nodes) {
      const pos = getPos(node);
      const neighbors = Array.from(neighborsByNode.get(node.id) ?? []).sort();
      const neighborsText = neighbors.length > 0 ? neighbors.join(', ') : 'Aucun';
      const entity = viewer.entities.add({
        id: `node:${node.id}`,
        position: Cartesian3.fromDegrees(pos.lon, pos.lat, Math.max(node.height_m, 80)),
        point: {
          pixelSize: 8,
          color: Color.CYAN,
          heightReference: HeightReference.NONE,
        },
        label: {
          text: node.id,
          font: '12px sans-serif',
          style: LabelStyle.FILL_AND_OUTLINE,
          outlineWidth: 2,
          verticalOrigin: VerticalOrigin.BOTTOM,
          pixelOffset: new Cartesian2(0, -12),
        },
        description: `<p>Nœud <b>${escapeHtml(node.id)}</b></p><p>Alt. : ${node.height_m} m</p><p>Voisins : ${escapeHtml(neighborsText)}</p>`,
      });
      nodeEntities.push(entity);
      nodeEntitiesById.set(node.id, entity);
    }

    if (pipes.length > PRIMITIVE_PIPE_THRESHOLD) {
      pipeCollection = new PolylineCollection();
      viewer.scene.primitives.add(pipeCollection);
      for (const pipe of pipes) {
        const fromNode = nodeById.get(pipe.from);
        const toNode = nodeById.get(pipe.to);
        if (!fromNode || !toNode) continue;

        const p1 = getPos(fromNode);
        const p2 = getPos(toNode);

        const polyline = pipeCollection.add({
          positions: Cartesian3.fromDegreesArray([p1.lon, p1.lat, p2.lon, p2.lat]),
          width: Math.max(2, pipe.diameter_mm / 100),
          material: createPrimitivePipeMaterial(pipeLineColor(pipe.kind ?? 'pipe')),
        });
        pipePolylinesById.set(pipe.id, polyline);
        addEquipmentMarker(pipe, (p1.lon + p2.lon) / 2, (p1.lat + p2.lat) / 2);
      }
    } else {
      for (const pipe of pipes) {
        const fromNode = nodeById.get(pipe.from);
        const toNode = nodeById.get(pipe.to);
        if (!fromNode || !toNode) continue;

        const p1 = getPos(fromNode);
        const p2 = getPos(toNode);

        const entity = viewer.entities.add({
          id: `pipe:${pipe.id}`,
          polyline: {
            positions: Cartesian3.fromDegreesArray([p1.lon, p1.lat, p2.lon, p2.lat]),
            width: Math.max(2, pipe.diameter_mm / 100),
            material: new PolylineGlowMaterialProperty({
              glowPower: 0.2,
              color: pipeLineColor(pipe.kind ?? 'pipe'),
            }),
            clampToGround: false,
          },
          description: buildPipeDescription(pipe),
        });
        pipeEntitiesById.set(pipe.id, entity);
        addEquipmentMarker(pipe, (p1.lon + p2.lon) / 2, (p1.lat + p2.lat) / 2);
      }
    }

  frameCamera();
  updateNodeLod();
  updateEquipmentStateLabels();
  updateColors();
  updateSelectionHighlight();
}

function cesiumRectangle(rect: GeoRectangle): Rectangle {
  return Rectangle.fromDegrees(rect.west, rect.south, rect.east, rect.north);
}

function currentCameraRect(): GeoRectangle | null {
  let focus = null;
  if (editorStore.selectedKind === 'node' && editorStore.selectedId) {
    const node = networkStore.nodes.find((item) => item.id === editorStore.selectedId);
    if (node) {
      focus = nodeLonLat(node, schematicKmPerUnit(networkStore.nodes));
    }
  }
  return cameraRectangleForNodes(networkStore.nodes, focus);
}

function applyCameraRectangle(rect: GeoRectangle, duration: number): void {
  if (!viewer) return;
  const destination = cesiumRectangle(rect);
  if (duration <= 0) {
    viewer.camera.setView({ destination });
  } else {
    viewer.camera.flyTo({ destination, duration });
  }
  viewer.scene.requestRender();
}

function clearFrameRetries(): void {
  for (const timer of frameRetryTimers) {
    window.clearTimeout(timer);
  }
  frameRetryTimers = [];
}

function frameNetwork(duration = 0, withRetries = false): void {
  const rect = currentCameraRect();
  if (!rect) return;
  applyCameraRectangle(rect, duration);
  if (!withRetries) return;
  clearFrameRetries();
  // Cesium réapplique parfois la vue globe au premier rendu : recadrer après coup.
  frameRetryTimers = [
    window.setTimeout(() => {
      const next = currentCameraRect();
      if (next) applyCameraRectangle(next, 0);
    }, 120),
    window.setTimeout(() => {
      const next = currentCameraRect();
      if (next) applyCameraRectangle(next, 0);
    }, 500),
  ];
}

function flyToSelectedNode(): void {
  if (!viewer) return;
  if (editorStore.selectedKind !== 'node' || !editorStore.selectedId) return;
  const rect = currentCameraRect();
  if (!rect) return;
  applyCameraRectangle(rect, 0.7);
}

function frameCamera(): void {
  frameNetwork(0, true);
}

function updateColors() {
  if (!viewer) return;
  const pressures = simulateStore.result?.pressures ?? {};
  const flows = simulateStore.result?.flows ?? {};

  if (Object.keys(pressures).length > 0) {
    updateNodePressureColors(pressures);
  } else {
    resetNodesToDefaultColor();
  }

  applyNovaDeficitHighlights();

  if (Object.keys(flows).length > 0) {
    updatePipeFlowColors(flows);
  } else {
    resetPipesToKindColor();
  }

  updateNodeLod();
}

function updateNodeLod() {
  if (!viewer) return;
  const height = viewer.camera.positionCartographic.height;
  cameraHeightM.value = height;
  const networkSize = networkStore.nodes.length;
  const stride = nodeStride(height, networkSize);
  const selectedKind = editorStore.selectedKind;
  const selectedNodeId = editorStore.selectedId;
  const novaDeficitIds = new Set(
    deficitSinkIds(simulateStore.sinkDiagnostics, simulateStore.novaVerdict),
  );

  nodeEntities.forEach((entity, index) => {
    const nodeId = entity.id?.startsWith('node:') ? entity.id.slice(5) : '';
    const selected = selectedKind === 'node' && selectedNodeId === nodeId;
    const contingency = contingencyViolationSet.value.has(nodeId);
    const novaDeficit = novaDeficitIds.has(nodeId);
    const basePixelSize = selected ? 14 : contingency || novaDeficit ? 10 : 8;
    const pointVisible = nodePointVisible(index, stride, {
      nodeId,
      selectedKind,
      selectedNodeId,
      isContingency: contingency,
      isNovaDeficit: novaDeficit,
    });
    const labelVisible = labelLodVisible(height, networkSize, {
      nodeId,
      selectedKind,
      selectedNodeId,
      isNovaDeficit: novaDeficit,
    });

    if (entity.point) {
      entity.point.show = new ConstantProperty(pointVisible);
      entity.point.pixelSize = new ConstantProperty(nodePointPixelSize(basePixelSize, height, networkSize));
    }
    if (entity.label) {
      entity.label.show = new ConstantProperty(labelVisible);
    }
    entity.show = pointVisible || labelVisible;
  });

  const equipmentLabelsVisible = height < SMALL_NETWORK_LABEL_MAX_HEIGHT;
  for (const entity of equipmentEntitiesById.values()) {
    if (entity.label) {
      entity.label.show = new ConstantProperty(equipmentLabelsVisible);
    }
  }

  // LOD écrase pixelSize : réappliquer les highlights NoVa après coup.
  applyNovaDeficitHighlights();
}
</script>

<style scoped>
.viewer-root {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.canvas-area {
  flex: 1;
  position: relative;
  min-height: 0;
  overflow: hidden;
}

.canvas-element {
  position: absolute;
  inset: 0;
  overflow: hidden;
}

.positioning-warning {
  position: absolute;
  top: 12px;
  left: calc(var(--map-sidebar-width) + var(--map-sidebar-inset) + 8px);
  z-index: 10;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 6px;
  background: rgba(28, 24, 12, 0.9);
  border: 1px solid rgba(245, 196, 75, 0.55);
  cursor: help;
  pointer-events: auto;
}

.positioning-warning-tooltip {
  max-width: 360px;
  white-space: pre-line;
  font-size: 12px;
  line-height: 1.4;
}

@media (max-width: 960px) {
  .positioning-warning {
    left: var(--map-sidebar-inset);
  }
}
</style>
