import {
  Color,
  ConstantProperty,
  Material,
  PolylineGlowMaterialProperty,
  type Entity,
  type Polyline,
} from 'cesium';
import { useNetworkStore } from 'src/stores/network';
import { useSimulateStore } from 'src/stores/simulate';
import {
  UNCONSTRAINED_NODE_CSS,
  contractMarginForNode,
  contractMarginToCss,
  hasContractMarginScale,
} from 'src/utils/contractMarginColor';
import { equipmentMarkerColor } from 'src/utils/equipmentLabels';
import { pressureRange, pressureToCss } from 'src/utils/pressureColor';

const CALIBRATION_RESIDUAL_LOW = Color.fromCssColorString('#66bb6a');
const CALIBRATION_RESIDUAL_HIGH = Color.fromCssColorString('#ef5350');
const NOVA_DEFICIT_COLOR = Color.fromCssColorString('#ff1744');
const NOVA_DEFICIT_PIXEL_SIZE = 16;

export function createPrimitivePipeMaterial(color: Color) {
  return Material.fromType('Color', {
    color: color.clone(),
  });
}

export function pipeLineColor(kind: string): Color {
  const base = kind && kind !== 'pipe' ? equipmentMarkerColor(kind) : '#FFB74D';
  return Color.fromCssColorString(base);
}

/** Objets Cesium du réseau affiché, indexés par identifiant métier. */
export interface NetworkMapEntities {
  nodeEntitiesById: ReadonlyMap<string, Entity>;
  pipeEntitiesById: ReadonlyMap<string, Entity>;
  pipePolylinesById: ReadonlyMap<string, Polyline>;
}

/** Coloration des nœuds et des conduites selon les résultats, le calage et les déficits. */
export function useNetworkMapColors({
  nodeEntitiesById,
  pipeEntitiesById,
  pipePolylinesById,
}: NetworkMapEntities) {
  const networkStore = useNetworkStore();
  const simulateStore = useSimulateStore();
  /**
   * Dernière couleur « résultat » appliquée par conduite. La passe de sélection repasse
   * sur toutes les conduites : sans ce relais elle réécrirait la couleur de type et le
   * réseau perdrait sa coloration débit au premier clic sur la carte.
   */
  const pipeResultColorById = new Map<string, Color>();

  function resetNodesToDefaultColor() {
    for (const entity of nodeEntitiesById.values()) {
      if (!entity.point) continue;
      entity.point.color = new ConstantProperty(Color.CYAN);
    }
  }

  function applyCalibrationResidualHighlights(pressures: Record<string, number>) {
    const residuals = networkStore.calibrationPressureResiduals;
    const residualEntries = Object.entries(residuals).filter(([, value]) => Number.isFinite(value));
    if (residualEntries.length === 0) {
      if (Object.keys(pressures).length === 0) {
        for (const entity of nodeEntitiesById.values()) {
          if (!entity.point) continue;
          entity.point.color = new ConstantProperty(Color.CYAN);
        }
      }
      return;
    }

    const geolocatedNodes = new Set(
      networkStore.nodes
        .filter((node) => node.lon != null && node.lat != null)
        .map((node) => node.id),
    );
    const maxResidual = Math.max(
      ...residualEntries.map(([, value]) => value),
      1e-9,
    );

    for (const [nodeId, entity] of nodeEntitiesById.entries()) {
      if (!entity.point) continue;
      const residual = residuals[nodeId];
      if (residual == null || !geolocatedNodes.has(nodeId)) {
        if (Object.keys(pressures).length === 0) {
          entity.point.color = new ConstantProperty(Color.CYAN);
        }
        continue;
      }

      const ratio = Math.max(0, Math.min(1, residual / maxResidual));
      entity.point.color = new ConstantProperty(Color.lerp(
        CALIBRATION_RESIDUAL_LOW,
        CALIBRATION_RESIDUAL_HIGH,
        ratio,
        new Color(),
      ));
    }
  }

  function updateNodePressureColors(pressures: Record<string, number>) {
    const useContract =
      simulateStore.novaActive &&
      !simulateStore.nominationChangedSinceLastRun &&
      hasContractMarginScale(simulateStore.pressureMargins, simulateStore.pressureSlips);
    if (useContract) {
      for (const [nodeId, entity] of nodeEntitiesById.entries()) {
        if (!entity.point) continue;
        const margin = contractMarginForNode(
          nodeId,
          simulateStore.pressureMargins,
          simulateStore.pressureSlips,
        );
        entity.point.color = new ConstantProperty(Color.fromCssColorString(
          margin == null ? UNCONSTRAINED_NODE_CSS : contractMarginToCss(margin),
        ));
      }
      return;
    }
    const values = Object.values(pressures);
    const { min, max } = pressureRange(values);
    for (const [nodeId, entity] of nodeEntitiesById.entries()) {
      const p = pressures[nodeId];
      if (p == null || !entity.point) continue;
      entity.point.color = new ConstantProperty(Color.fromCssColorString(pressureToCss(p, min, max)));
    }
  }

  function applyNovaDeficitHighlights() {
    if (simulateStore.nominationChangedSinceLastRun) return;
    const slips = simulateStore.pressureSlips;
    if (slips.length === 0) return;
    for (const slip of slips) {
      if (slip.shortfall_bar <= 0) continue;
      const entity = nodeEntitiesById.get(slip.node_id);
      if (!entity?.point) continue;
      entity.point.color = new ConstantProperty(NOVA_DEFICIT_COLOR);
      entity.point.pixelSize = new ConstantProperty(NOVA_DEFICIT_PIXEL_SIZE);
    }
  }

  function updatePipeFlowColors(flows: Record<string, number>) {
    const maxFlow = Math.max(...Object.values(flows).map(Math.abs), 1);

    for (const [pipeId, entity] of pipeEntitiesById.entries()) {
      const flow = flows[pipeId] ?? 0;
      const ratio = Math.abs(flow) / maxFlow;
      const color = Color.fromHsl(0.33 * (1 - ratio), 1.0, 0.5);
      pipeResultColorById.set(pipeId, color);
      if (!entity.polyline) continue;
      entity.polyline.material = new PolylineGlowMaterialProperty({
        glowPower: 0.3,
        color,
      });
    }

    for (const [pipeId, polyline] of pipePolylinesById.entries()) {
      const flow = flows[pipeId] ?? 0;
      const ratio = Math.abs(flow) / maxFlow;
      const color = Color.fromHsl(0.33 * (1 - ratio), 1.0, 0.5);
      pipeResultColorById.set(pipeId, color);
      polyline.material = createPrimitivePipeMaterial(color);
    }
  }

  /**
   * Aucun débit à afficher (pas de run, ou nomination modifiée depuis le dernier verdict) :
   * les conduites reviennent à leur couleur de type, sinon une coloration périmée continue
   * de se lire comme un résultat.
   */
  function resetPipesToKindColor() {
    pipeResultColorById.clear();
    const kindOf = (pipeId: string) =>
      networkStore.pipes.find((pipe) => pipe.id === pipeId)?.kind ?? 'pipe';

    for (const [pipeId, entity] of pipeEntitiesById.entries()) {
      if (!entity.polyline) continue;
      entity.polyline.material = new PolylineGlowMaterialProperty({
        glowPower: 0.2,
        color: pipeLineColor(kindOf(pipeId)),
      });
    }

    for (const [pipeId, polyline] of pipePolylinesById.entries()) {
      polyline.material = createPrimitivePipeMaterial(pipeLineColor(kindOf(pipeId)));
    }
  }

  return {
    pipeResultColorById,
    resetNodesToDefaultColor,
    applyCalibrationResidualHighlights,
    updateNodePressureColors,
    applyNovaDeficitHighlights,
    updatePipeFlowColors,
    resetPipesToKindColor,
  };
}
