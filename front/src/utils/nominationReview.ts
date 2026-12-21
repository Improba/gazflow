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

type Impossibility = Extract<NovaResponse['outcome'], { verdict: 'infeasible' }>;

// The verdict and its kind always come from the engine. A known diagnostic
// can add a quantity to the explanation, never change the verdict.
export function explainProof(proof: Impossibility): string {
  if (proof.proof_kind === 'disconnected_exit') {
    return 'Au moins un point de soutirage ne peut être relié à aucune entrée susceptible de fournir du gaz.';
  }
  const shortfall = /^total maximum net injection (-[0-9.e+-]+) kg\/s below zero beyond [0-9.e+-]+ kg\/s$/.exec(proof.reason);
  const deficit = shortfall && -Number(shortfall[1]);
  if (deficit && Number.isFinite(deficit) && deficit > 0) {
    return 'Même au maximum autorisé, les injections restent insuffisantes pour couvrir les soutirages. Déficit avant combustible estimé à ' + flow(deficit) + ' kg/s.';
  }
  if (proof.reason.startsWith('total minimum net injection ') && proof.reason.endsWith(' with no fuel consumer')) {
    return 'Les injections minimales dépassent les soutirages possibles et aucun équipement ne peut consommer cet excédent.';
  }
  return 'Les limites de débit et les commandes de cette étude ne permettent pas d’équilibrer les entrées et les sorties.';
}

export function attemptSummary(verified: boolean, reason: string | null): string {
  if (verified) return 'Le rejeu hydraulique respecte les contraintes.';
  if (reason?.startsWith('mass balance cut: zone ')) {
    return 'Les débits disponibles ne permettent pas d’équilibrer la zone avec ces commandes.';
  }
  if (reason === 'local search did not produce a verified point') {
    return 'La recherche n’a trouvé aucun point vérifié avec ces commandes.';
  }
  return reason ? 'Consulter le diagnostic de cet essai.' : 'Aucun diagnostic fourni.';
}

const modes: Record<string, string> = {
  stopped: 'arrêt', forced_bypass: 'dérivation forcée', in_service: 'en service', simplified: 'modèle simplifié',
};

export function describeStations(label: string): string[] {
  if (label === 'base configuration') return ['Configuration de référence'];
  const commands = [];
  for (const part of label.split(', ')) {
    const [id, mode, extra] = part.split('=');
    if (!id || !mode || extra !== undefined || !Object.hasOwn(modes, mode)) return [label];
    commands.push(id + ' · ' + modes[mode]);
  }
  return commands;
}
