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
