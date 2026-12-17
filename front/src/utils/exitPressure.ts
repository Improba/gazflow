import type { NetworkDocument } from 'src/services/apiV2';

type Margin = { node: string; side: 'min' | 'max'; pressurePa: number; boundPa: number; marginPa: number };

// Geometry bounds are distinct from a nomination's contractual delivery requirements.
export function exitPressure(document: NetworkDocument, revision: string, pressures: Record<string, number>) {
  if (revision !== document.network_sha256) return;
  let smallest: Margin | undefined;
  let total = 0;
  let observed = 0;
  for (const node of document.network.nodes) {
    if (node.kind !== 'exit') continue;
    total++;
    const p = pressures[node.id];
    const limits = node.pressure_bounds_pa_abs;
    if (!Number.isFinite(p) || p <= 0 || !limits) continue;
    let covered = false;
    for (const side of ['min', 'max'] as const) {
      const boundPa = limits[side];
      if (boundPa == null || !Number.isFinite(boundPa) || boundPa <= 0) continue;
      const marginPa = side === 'min' ? p - boundPa : boundPa - p;
      if (!smallest || marginPa < smallest.marginPa) {
        smallest = { node: node.id, side, pressurePa: p, boundPa, marginPa };
      }
      covered = true;
    }
    if (covered) observed++;
  }
  return { total, observed, smallest };
}
