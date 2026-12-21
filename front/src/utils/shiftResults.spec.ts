import { describe, expect, it } from 'vitest';
import { readShift } from './shiftResults';

function fixture() {
  return {
    schema: 'gazflow-shift-result/v1', cycles: 2, restored_actions: 2, committed_actions: 4,
    pending_acknowledgements: 1, schedule_complete: false, input_sha256: '0'.repeat(64), head_sha256: 'a'.repeat(64),
    receipts: [0, 60000].map(t => ({
      issued_utc_ms: t, received_utc_ms: t + 7000, verdict: t ? 'ambiguous' : 'abstain',
      record_sha256: '1'.repeat(64), plan_at_reception: 'nominal',
      assessment: { utc_ms: t, alarms: t ? [{ kind: 'simulated_loss', location: {
        candidates: ['up', 'down'], resolved: null as string | null,
      } }] : [] },
    })),
  };
}

function withRegisterChecks(first: unknown, second: unknown) {
  const file = fixture();
  return {
    ...file,
    receipts: file.receipts.map((row, i) => ({
      ...row,
      verdict: 'clear',
      assessment: { ...row.assessment, alarms: [] },
      register_checks: i === 0 ? first : second,
    })),
  };
}

describe('Relecture des messages de surveillance', () => {
  it('conserve les autres dossiers dans leur parcours', () => {
    expect(readShift('{"kind":"transient"}')).toBeUndefined();
    expect(() => readShift('{"schema":"gazflow-shift/v1"}')).toThrow();
  });
  it('distingue les messages reçus des acquittements et des périodes observables', () => {
    const report = readShift(JSON.stringify(fixture()))!;
    expect(readShift(JSON.stringify(fixture()).replace('gazflow', '\\u0067azflow'))).toEqual(report);
    expect(report.complete).toBe(false);
    expect(report.pending).toBe(1);
    expect(report.abstentions).toBe(1);
    expect(report.alerts).toBe(1);
    expect(report.ambiguous).toBe(1);
    expect(report.rows[1]).toMatchObject({ delay: 7, section: 'Amont ou Aval' });
    expect(report.checkedPoints).toEqual([]);
    expect(report.rows[1].registerChecks).toBeUndefined();
    expect(report.rows[1].meterDiscrepancies).toBeUndefined();
  });
  it('conserve le filtrage des anciens résultats sans contrôle d’index', () => {
    const report = readShift(JSON.stringify(withRegisterChecks(undefined, undefined)))!;
    expect(report.rows.map(row => row.review)).toEqual([false, false]);
  });
  it('affiche les contrôles d’index dans l’ordre des points, quel que soit l’ordre des clés JSON', () => {
    const file = withRegisterChecks(
      { entry: 'consistent', middle: 'consistent', exit: 'consistent' },
      { exit: 'conflict', middle: 'missing_meter', entry: 'unavailable' },
    );
    const report = readShift(JSON.stringify(file))!;
    expect(report.checkedPoints).toEqual(['entry', 'middle', 'exit']);
    expect(report.rows[1].registerChecks).toEqual([
      { point: 'entry', status: 'unavailable' },
      { point: 'middle', status: 'missing_meter' },
      { point: 'exit', status: 'conflict' },
    ]);
    expect(report.rows.map(row => row.review)).toEqual([false, true]);
    expect(report.alerts).toBe(0);
    expect(report.abstentions).toBe(0);
  });
  it.each(['unavailable', 'missing_meter', 'conflict'])(
    'inclut une minute au bilan sans écart confirmé dans les points à examiner si le contrôle indique %s',
    status => {
      const file = withRegisterChecks({ middle: status }, { middle: 'consistent' });
      const report = readShift(JSON.stringify(file))!;
      expect(report.checkedPoints).toEqual(['middle']);
      expect(report.rows.map(row => row.review)).toEqual([true, false]);
    },
  );
  it('refuse les contrôles d’index mal formés, incomplets ou associés à d’autres points', () => {
    const valid = { entry: 'consistent' };
    for (const invalid of [
      undefined, null, [], {}, 'consistent', 3, true,
      { entry: 'consistent', up: 'conflict' },
      { ['__proto__']: 'consistent' },
      { constructor: 'consistent' },
      { entry: 'constructor' },
      { entry: 'unknown' },
      { entry: true },
      { entry: null },
      { entry: ['consistent'] },
      { entry: { status: 'consistent' } },
      { middle: 'consistent' },
      { entry: 'consistent', exit: 'consistent' },
    ]) {
      expect(() => readShift(JSON.stringify(withRegisterChecks(valid, invalid)))).toThrow();
    }
    expect(() => readShift(JSON.stringify(withRegisterChecks(undefined, valid)))).toThrow();
  });
  it('refuse une chronologie incohérente, une alerte masquée ou un plan inconnu', () => {
    for (const edit of [
      (f: ReturnType<typeof fixture>) => { f.receipts[1].received_utc_ms = 120001; },
      (f: ReturnType<typeof fixture>) => { f.receipts[0].received_utc_ms = 90000; },
      (f: ReturnType<typeof fixture>) => { f.receipts[1].issued_utc_ms = 0; },
      (f: ReturnType<typeof fixture>) => { f.receipts[1].verdict = 'clear'; },
      (f: ReturnType<typeof fixture>) => { f.receipts[0].plan_at_reception = 'constructor'; },
      (f: ReturnType<typeof fixture>) => { f.receipts[1].assessment.alarms[0].location.resolved = 'down'; },
      (f: ReturnType<typeof fixture>) => { f.pending_acknowledgements = 2; },
      (f: ReturnType<typeof fixture>) => { f.restored_actions = 10; },
      (f: ReturnType<typeof fixture>) => { f.head_sha256 = 'abc'; },
    ]) {
      const file = fixture();
      edit(file);
      expect(() => readShift(JSON.stringify(file))).toThrow();
    }
  });
});

describe('Disponibilité des bilans de masse', () => {
  const valid = { residual_kg_s: 0.1, half_width_kg_s: 0.01 };
  function series(pattern: string[][]) {
    const row = fixture().receipts[0];
    const receipts = pattern.map((missing, i) => ({
      ...row,
      issued_utc_ms: i * 60000,
      received_utc_ms: i * 60000 + 7000,
      assessment: {
        ...row.assessment,
        utc_ms: i * 60000,
        unobservable_sections: missing,
        balances: Object.fromEntries(['up', 'down'].filter(id => !missing.includes(id)).map(id => [id, valid])),
      },
    }));
    return { ...fixture(), cycles: receipts.length, receipts, committed_actions: receipts.length * 2 };
  }
  it('exclut l’amorçage, sépare les tronçons et fusionne les clôtures consécutives', () => {
    const report = readShift(JSON.stringify(series([['up', 'down'], ['down'], ['down', 'up'], [], ['down']])))!;
    expect(report.coverage).toMatchObject({ minutes: 3, total: 4, gaps: [
      { label: 'Amont', minutes: 1, longest: 1 },
      { label: 'Aval', minutes: 3, longest: 2, windows: [
        { start: 60000, end: 120000, minutes: 2 },
        { start: 240000, end: 240000, minutes: 1 },
      ] },
    ] });
    expect(report.abstentions).toBe(5);
    expect(report.alerts).toBe(0);
    expect(readShift(JSON.stringify(fixture()))!.coverage).toBeUndefined();
  });
  it('distingue la réception après 60 s du défaut de bilan et des acquittements', () => {
    const f = series([['up', 'down'], [], []]);
    f.cycles++;
    f.committed_actions++;
    for (const [i, extra] of [[1, 0], [2, 1]]) {
      f.receipts[i].received_utc_ms = f.receipts[i].issued_utc_ms + 60000 + extra;
      f.receipts[i].plan_at_reception = 'expired';
    }
    const report = readShift(JSON.stringify(f))!;
    expect(report).toMatchObject({ unseen: 1, late: 1, coverage: { minutes: 0, total: 2 } });
    expect(readShift(JSON.stringify(fixture()))!.unseen).toBe(0);
  });
  it('conserve les écarts à vérifier par tronçon et le verdict des minutes sans bilan', () => {
    const f = series([['up', 'down'], ['down', 'up'], ['down', 'up'], []]);
    for (const row of f.receipts) Object.assign(row, { register_checks: { middle: 'unavailable' } });
    const before = readShift(JSON.stringify(f))!;
    const discrepancies = {
      down: { residual_kg_s: 0.41, half_width_kg_s: 0.06666666666666667 },
      up: { residual_kg_s: 0.52, half_width_kg_s: 0.06666666666666667 },
    };
    Object.assign(f.receipts[2], { meter_discrepancies: discrepancies });
    const report = readShift(JSON.stringify(f))!;
    expect(report.rows[2]).toMatchObject({ verdict: 'abstain', alert: false, review: true });
    expect(report.rows[2].section).toBeUndefined();
    expect(report.rows.map(row => row.meterDiscrepancies)).toEqual([
      undefined, undefined, [
        { label: 'Amont', residual: discrepancies.up.residual_kg_s, halfWidth: discrepancies.up.half_width_kg_s },
        { label: 'Aval', residual: discrepancies.down.residual_kg_s, halfWidth: discrepancies.down.half_width_kg_s },
      ], undefined,
    ]);
    expect(report.coverage).toEqual(before.coverage);
    expect(report.alerts).toBe(0);
    expect(report.ambiguous).toBe(0);
    expect(report.abstentions).toBe(before.abstentions);
  });
  it('valide un écart sur un seul tronçon sans bilan', () => {
    const f = series([['up', 'down'], ['up'], ['up']]);
    Object.assign(f.receipts[2], { meter_discrepancies: { up: { ...valid, residual_kg_s: 0.42 } } });
    expect(() => readShift(JSON.stringify(f))).toThrow();
    for (const [i, row] of f.receipts.entries()) {
      Object.assign(row, { register_checks: { entry: i === 1 ? 'unavailable' : 'consistent' } });
    }
    expect(readShift(JSON.stringify(f))!.rows[2].meterDiscrepancies)
      .toEqual([{ label: 'Amont', residual: 0.42, halfWidth: valid.half_width_kg_s }]);
  });
  it('refuse les écarts mal formés ou associés à un tronçon doté d’un bilan', () => {
    for (const invalid of [
      null, [], {}, 0, 'up', { down: valid }, { up: valid, other: valid }, { ['__proto__']: valid },
      { up: { ...valid, residual_kg_s: 0.31 } }, { up: { ...valid, residual_kg_s: -2 } },
      { up: null }, { up: 0.42 }, { up: {} }, { up: { residual_kg_s: 0.42 } },
      { up: { ...valid, residual_kg_s: '0.42' } }, { up: { ...valid, residual_kg_s: Infinity } },
      { up: { ...valid, half_width_kg_s: -1 } },
      { up: { residual_kg_s: 1e308, half_width_kg_s: 1e308 } },
    ]) {
      const f = series([['up', 'down'], ['up'], ['up']]);
      for (const row of f.receipts) Object.assign(row, { register_checks: { middle: 'unavailable' } });
      Object.assign(f.receipts[2], { meter_discrepancies: invalid });
      expect(() => readShift(JSON.stringify(f))).toThrow();
    }
    const f = fixture();
    Object.assign(f.receipts[1], { meter_discrepancies: { up: valid } });
    expect(() => readShift(JSON.stringify(f))).toThrow();
  });
  it('refuse les trous, sections étrangères, doubles comptes et bornes invalides', () => {
    const f = series([['up', 'down'], ['up']]);
    for (const patch of [
      { unobservable_sections: ['up', 'up'] }, { unobservable_sections: ['other'] },
      { unobservable_sections: [] }, { balances: { up: valid } }, { balances: { x: valid } },
      { balances: { down: { ...valid, half_width_kg_s: -1 } } },
      { balances: undefined }, { balances: undefined, unobservable_sections: undefined },
    ]) {
      const bad = structuredClone(f);
      Object.assign(bad.receipts[1].assessment, patch);
      expect(() => readShift(JSON.stringify(bad))).toThrow();
    }
    expect(() => readShift(JSON.stringify(series([[], ['up']])))).toThrow();
    f.receipts[1].verdict = 'clear';
    expect(() => readShift(JSON.stringify(f))).toThrow();
  });
});
