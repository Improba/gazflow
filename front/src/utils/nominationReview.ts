import type { NovaResponse } from 'src/services/apiV2';

type Verified = Extract<NovaResponse['outcome'], { verdict: 'feasible' }>;
type Margin = Verified['margins'][number];
export type ReviewRow = {
  node: string;
  pressure: number;
  lower?: number;
  upper?: number;
  delivered: number;
  nominated?: Margin;
  network?: Margin;
};

export function reviewPoints(outcome: Verified): ReviewRow[] {
  const points = new Map<string, ReviewRow>();
  for (const [node, point] of Object.entries(outcome.boundaries)) {
    const bounds = point.nominated_injection_bounds_kg_s;
    const fixed = point.nominated_mass_injection_kg_s ?? undefined;
    points.set(node, {
      node, pressure: point.pressure_pa_abs, delivered: point.delivered_mass_injection_kg_s,
      lower: bounds?.min ?? fixed, upper: bounds?.max ?? fixed,
    });
  }
  for (const margin of outcome.margins) {
    const row = points.get(margin.object);
    if (!row || margin.unit !== 'Pa' || !Number.isFinite(margin.margin)) continue;
    const key = margin.quantity === 'nominated_pressure' ? 'nominated'
      : margin.quantity === 'node_pressure' ? 'network' : undefined;
    if (key && (!row[key] || margin.margin < row[key].margin)) row[key] = margin;
  }
  const score = (r: ReviewRow) => r.nominated?.margin ?? Infinity;
  return [...points.values()].sort((a, b) => score(a) - score(b) || a.node.localeCompare(b.node, 'fr'));
}

export function bar(pa: number) {
  const magnitude = Math.abs(pa);
  if (magnitude > 0 && magnitude < 1) return (pa / 1e5).toExponential(2).replace('.', ',');
  return (pa / 1e5).toLocaleString('fr-FR', { minimumFractionDigits: 2, maximumFractionDigits: 5 });
}

export function flow(value: number) {
  if (value !== 0 && Math.abs(value) < .00001) return value.toExponential(2).replace('.', ',');
  return value.toLocaleString('fr-FR', { maximumFractionDigits: 5 });
}

export function flowRange(row: ReviewRow) {
  const { lower, upper } = row;
  if (lower !== undefined && upper !== undefined) {
    return lower === upper ? flow(lower) : flow(lower) + ' à ' + flow(upper);
  }
  if (lower !== undefined) return '≥ ' + flow(lower);
  if (upper !== undefined) return '≤ ' + flow(upper);
  return 'Non fixé';
}

function csvCell(value?: string | number) {
  if (value == null) return '';
  if (typeof value === 'number') return String(value).replace('.', ',');
  const escaped = value.replace(/[\r\n\t]/g, ' ').replaceAll('"', '""');
  return '"' + (/^\s*[=+@-]/.test(escaped) ? "'" : '') + escaped + '"';
}

export function pointCsv(run: NovaResponse, points: ReviewRow[]) {
  const headers = ['Calcul', 'Révision réseau', 'Point', 'Injection min (kg/s)', 'Injection max (kg/s)',
    'Injection calculée (kg/s)', 'Pression absolue (Pa)'];
  for (const group of ['Nomination', 'Réseau']) {
    headers.push(group + ' borne', group + ' marge (Pa)', group + ' tolérance (Pa)');
  }
  const rows = points.map(row => [
    run.run_id, run.model_stamp.network_sha256, row.node, row.lower, row.upper,
    row.delivered, row.pressure, ...[row.nominated, row.network].flatMap(m => [
      m ? (m.bound === 'min' ? 'basse' : 'haute') : undefined, m?.margin, m?.tolerance_si,
    ]),
  ].map(csvCell).join(';'));
  return '\uFEFF' + [headers.join(';'), ...rows].join('\r\n') + '\r\n';
}
