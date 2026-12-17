const { test } = require('node:test');
const assert = require('node:assert/strict');
const { summarize } = require('./f1-timing.cjs');
const days = ['nominal', 'peak', 'outage'].map(variant => ({
  variant, elapsed_ms: 60000, second_ms: 60000, status: 'converged', time_s: 86400, issues: [],
}));
test('Seuils inclus, aucune dispense pour l’un des trois calculs', () => {
  assert.equal(summarize(days, 360000).within_budget, true);
  assert.equal(summarize(days, 360001).within_budget, false);
  for (const change of [{ elapsed_ms: 60001 }, { second_ms: 60001 }, { second_ms: null },
                        { second_ms: NaN }, { elapsed_ms: -1 }, { time_s: 86399 }, { status: 'ill_posed' }]) {
    const changed = [...days.slice(0, 2), { ...days[2], ...change }];
    assert.equal(summarize(changed, 360000).within_budget, false);
  }
});
test('Les refus physiques sont indépendants du délai', () => {
  const report = summarize(days.map(x => ({ ...x, issues: ['Pression'] })), 360000);
  assert.equal(report.within_budget, true);
  assert.equal(report.flagged, 3);
});
test('Une variante manquante ou répétée empêche toute conclusion', () => {
  assert.throws(() => summarize(days.slice(0, 2), 360000));
  assert.throws(() => summarize([...days.slice(0, 2), days[1]], 360000));
});
