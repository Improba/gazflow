import type { TransientStep } from '../services/apiV2';
import type { ComparisonRun } from './transientComparison';

const day = 86400;

export type InventoryRow = {
  index: number;
  stock?: number;
  change?: number;
  pressure?: { node: string; difference: number };
};

function peakChange(a: TransientStep, b: TransientStep) {
  const before = a.pressure_pa_abs;
  const after = b.pressure_pa_abs;
  if (!before || !after) return;
  const nodes = Object.keys(before);
  if (!nodes.length || nodes.length !== Object.keys(after).length) return;
  let peak: InventoryRow['pressure'];
  for (const node of nodes) {
    const p = before[node];
    const q = after[node];
    if (!Object.hasOwn(after, node) || !Number.isFinite(p) || !Number.isFinite(q) || !(p! > 0) || !(q! > 0)) return;
    const difference = q! - p!;
    if (!peak || Math.abs(difference) > Math.abs(peak.difference)) peak = { node, difference };
  }
  return peak;
}

// Compare exact elapsed-day boundaries. Never bridge a missing output or
// turn a stopped calculation into a forecast at its requested horizon.
export function dailyInventory(run: ComparisonRun) {
  const summary = run.summary;
  if (!summary || run.status === 'running') return;
  const origin = summary.initial_time_s;
  const end = summary.last_accepted_time_s;
  if (!Number.isSafeInteger(origin) || origin < 0 || end == null || !Number.isFinite(end)
    || end > Number.MAX_SAFE_INTEGER || end - origin < day) return;
  const count = Math.floor((end - origin) / day);
  const first = Math.max(1, count - 6);
  const initial = summary.initial?.linepack_kg;
  const min = initial?.min;
  const max = initial?.max;
  const coverage = initial?.coverage;
  const start = min && max && coverage?.complete === 1 && coverage.missing === 0 && coverage.partial === 0
    && min.time_s === origin && max.time_s === origin && min.location === 'network' && max.location === 'network'
    && Number.isFinite(min.value) && min.value >= 0 && min.value === max.value ? min.value : undefined;
  const points = new Map<number, TransientStep | null>();
  for (const step of run.steps) {
    const i = (step.time_s - origin) / day;
    if (!Number.isInteger(i) || i < Math.max(1, first - 1) || i > count) continue;
    points.set(i, points.has(i) ? null : step);
  }
  const mass = (i: number) => {
    if (i === 0) return start;
    const value = points.get(i)?.linepack_kg;
    return value != null && Number.isFinite(value) && value >= 0 ? value : undefined;
  };
  const rows: InventoryRow[] = [];
  for (let i = first; i <= count; i++) {
    const a = points.get(i - 1);
    const b = points.get(i);
    const previous = mass(i - 1);
    const stock = mass(i);
    const row: InventoryRow = { index: i };
    if (stock != null) {
      row.stock = stock;
      if (previous != null) row.change = stock - previous;
    }
    const peak = a && b && peakChange(a, b);
    if (peak) row.pressure = peak;
    rows.push(row);
  }
  return { rows, first, origin, end: origin + count * day };
}
