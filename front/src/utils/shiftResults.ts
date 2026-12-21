/** Local display of the synthetic two-section replay. No server archive or control action. */
const plans = {
  nominal: 'Nominal', reduced: 'Réduction', infeasible: 'Infaisable', unavailable: 'Indisponible', expired: 'Périmé',
};
const labels = {
  alarm: 'Écart confirmé', ambiguous: 'Zone incertaine', abstain: 'Indéterminé', clear: 'Sans écart confirmé',
};
const sections = { up: 'Amont', down: 'Aval' };
const registerPoints = ['entry', 'middle', 'exit'] as const;
export const registerPointLabels = { entry: 'Entrée', middle: 'Point intermédiaire', exit: 'Sortie' };
export const registerCheckLabels = {
  consistent: 'Compatible avec le débit',
  unavailable: 'Index inexploitable',
  conflict: 'Contradiction avec le débit',
  missing_meter: 'Débit local indisponible',
};
const hash = /^[a-f0-9]{64}$/;

function requireField(condition: unknown): asserts condition {
  if (!condition) throw new Error('Résultat de surveillance incohérent ou incomplet.');
}

function record(value: unknown): asserts value is Record<string, unknown> {
  requireField(value != null && typeof value === 'object' && !Array.isArray(value));
}

function integer(value: unknown): value is number {
  return typeof value === 'number' && Number.isSafeInteger(value);
}

function instant(value: unknown): value is number {
  return integer(value) && Math.abs(value) <= 8_640_000_000_000_000;
}

function key<T extends object>(table: T, id: unknown): id is keyof T {
  return typeof id === 'string' && Object.hasOwn(table, id);
}

function readRegisterChecks(raw: Record<string, unknown>) {
  if (!Object.hasOwn(raw, 'register_checks')) return;
  const checks = raw.register_checks;
  record(checks);
  const points = registerPoints.flatMap(point => {
    if (!Object.hasOwn(checks, point)) return [];
    const status = checks[point];
    requireField(key(registerCheckLabels, status));
    return [{ point, status }];
  });
  requireField(points.length > 0 && points.length === Object.keys(checks).length);
  return points;
}

type Section = keyof typeof sections;
const sectionIds = ['up', 'down'] as const;

function readBalance(value: unknown) {
  record(value);
  const { residual_kg_s: residual, half_width_kg_s: halfWidth } = value;
  requireField(typeof residual === 'number' && Number.isFinite(residual)
    && typeof halfWidth === 'number' && halfWidth >= 0 && Number.isFinite(halfWidth + Math.abs(residual)));
  return { residual, halfWidth };
}

function readUnavailable(assessment: Record<string, unknown>) {
  // Older extracts may omit both fields. We cannot infer coverage from verdicts.
  if (!Object.hasOwn(assessment, 'unobservable_sections') && !Object.hasOwn(assessment, 'balances')) return;
  const { balances, unobservable_sections: missing } = assessment;
  record(balances);
  requireField(Array.isArray(missing) && missing.length <= 2 && missing.every(id => key(sections, id))
    && new Set(missing).size === missing.length);
  requireField(Object.keys(balances).length + missing.length === 2);
  for (const id of sectionIds) {
    requireField(Object.hasOwn(balances, id) !== missing.includes(id));
    if (!missing.includes(id)) readBalance(balances[id]);
  }
  return sectionIds.filter(id => missing.includes(id));
}

function readMeterDiscrepancies(raw: Record<string, unknown>, unavailable: Section[] | undefined) {
  if (!Object.hasOwn(raw, 'meter_discrepancies')) return;
  const discrepancies = raw.meter_discrepancies;
  record(discrepancies);
  const entries = sectionIds.flatMap(id => {
    if (!Object.hasOwn(discrepancies, id)) return [];
    requireField(unavailable?.includes(id));
    const balance = readBalance(discrepancies[id]);
    requireField(balance.residual - balance.halfWidth > 0.30);
    return [{ label: sections[id], ...balance }];
  });
  requireField(entries.length > 0 && entries.length === Object.keys(discrepancies).length);
  return entries;
}

function coverage(rows: ReturnType<typeof receipt>[]) {
  if (!rows[0]?.unavailable) return;
  // The initial receipt has no previous inventory for the first difference.
  requireField(rows[0].unavailable.length === 2);
  const gaps = sectionIds.map((id: Section) => {
    const windows: { start: number; end: number; minutes: number }[] = [];
    let minutes = 0;
    for (const row of rows.slice(1)) {
      if (!row.unavailable?.includes(id)) continue;
      minutes++;
      const last = windows.at(-1);
      if (last && row.issued === last.end + 60000) {
        last.end = row.issued;
        last.minutes++;
      } else {
        windows.push({ start: row.issued, end: row.issued, minutes: 1 });
      }
    }
    return { label: sections[id], minutes, windows, longest: Math.max(0, ...windows.map(w => w.minutes)) };
  });
  return { gaps, minutes: rows.slice(1).filter(row => row.unavailable?.length).length, total: rows.length - 1 };
}

function receipt(raw: unknown) {
  record(raw);
  const { issued_utc_ms: issued, received_utc_ms: received, verdict, assessment, plan_at_reception: plan } = raw;
  requireField(instant(issued) && instant(received) && received >= issued + 5000 && Number.isSafeInteger(received - issued));
  requireField(key(plans, plan) && key(labels, verdict));
  requireField((plan !== 'nominal' && plan !== 'reduced') || received - issued <= 60000);
  requireField(typeof raw.record_sha256 === 'string' && hash.test(raw.record_sha256));
  record(assessment);
  requireField(assessment.utc_ms === issued && Array.isArray(assessment.alarms));
  const other: string[] = [];
  let section: string | undefined;
  for (const alarm of assessment.alarms as unknown[]) {
    record(alarm);
    if (alarm.kind === 'simulated_loss') {
      requireField(!section);
      const location = alarm.location;
      record(location);
      requireField(Array.isArray(location.candidates) && location.candidates.length > 0
        && location.candidates.length <= 2 && new Set(location.candidates).size === location.candidates.length);
      const zones = (location.candidates as unknown[]).map(id => {
        requireField(key(sections, id));
        return sections[id];
      });
      requireField(zones.length === 1
        ? verdict === 'alarm' && location.resolved === location.candidates[0]
        : verdict === 'ambiguous' && location.resolved === null);
      section = zones.join(' ou ');
    } else if (alarm.kind === 'instrument_drift') other.push('Dérive instrumentale');
    else if (alarm.kind === 'unavailable') other.push('Données indisponibles');
    else requireField(false);
  }
  const alert = verdict === 'alarm' || verdict === 'ambiguous';
  requireField(alert === Boolean(section));
  const registerChecks = readRegisterChecks(raw);
  const unavailable = readUnavailable(assessment);
  requireField(!unavailable?.length || verdict !== 'clear');
  const meterDiscrepancies = readMeterDiscrepancies(raw, unavailable);
  return { issued, received, unavailable, verdict, alert, section, label: labels[verdict], plan: plans[plan],
    other, registerChecks, meterDiscrepancies,
    delay: (received - issued) / 1000,
    review: received - issued > 60000 || verdict !== 'clear' || other.length > 0 || plan !== 'nominal'
      || (registerChecks?.some(check => check.status !== 'consistent') ?? false) };
}

export function readShift(content: string) {
  // Avoid a second parse of large hydraulic results.
  if (!content.includes('gazflow-shift') && !content.includes('\\u')) return;
  const report: unknown = JSON.parse(content);
  record(report);
  if (typeof report.schema !== 'string' || !report.schema.startsWith('gazflow-shift')) return;
  requireField(report.schema === 'gazflow-shift-result/v1');
  const { receipts, cycles, pending_acknowledgements: pending, schedule_complete: complete,
    committed_actions: committed, restored_actions: restored } = report;
  requireField(typeof complete === 'boolean' && integer(restored) && integer(committed)
    && restored >= 0 && restored <= committed && committed <= 6000);
  requireField(integer(cycles) && cycles >= 0 && cycles <= committed && integer(pending) && pending >= 0
    && pending <= Math.min(3, cycles) && Array.isArray(receipts) && receipts.length <= cycles
    && receipts.length >= cycles - pending && receipts.length <= cycles - pending + 1
    && committed >= cycles + receipts.length);
  requireField(typeof report.input_sha256 === 'string' && hash.test(report.input_sha256)
    && typeof report.head_sha256 === 'string' && hash.test(report.head_sha256));
  const rows = (receipts as unknown[]).map(receipt);
  const checkedPoints = rows[0]?.registerChecks?.map(check => check.point) ?? [];
  rows.forEach((row, i) => {
    if (i) requireField(row.issued === rows[i - 1].issued + 60000 && row.received >= rows[i - 1].received);
    requireField(Boolean(row.unavailable) === Boolean(rows[0].unavailable));
    const checks = row.registerChecks ?? [];
    for (const signal of row.meterDiscrepancies ?? []) {
      requireField(i >= 2);
      const end = signal.label === sections.up ? 'entry' : 'exit';
      const pair = [...(rows[i - 1].registerChecks ?? []), ...checks];
      requireField(pair.some(c => c.status === 'unavailable' && (c.point === 'middle' || c.point === end)));
      requireField(!pair.some(c => c.status === 'conflict'));
    }
    requireField(checks.length === checkedPoints.length && checks.every((check, j) => check.point === checkedPoints[j]));
  });
  return { rows, cycles, pending, restored, committed, complete, checkedPoints,
    coverage: coverage(rows), late: rows.filter(row => row.delay > 60).length, unseen: cycles - rows.length,
    alerts: rows.filter(r => r.alert).length, ambiguous: rows.filter(r => r.verdict === 'ambiguous').length,
    abstentions: rows.filter(r => r.verdict === 'abstain').length, input: report.input_sha256, head: report.head_sha256 };
}

export type ShiftResult = NonNullable<ReturnType<typeof readShift>>;
