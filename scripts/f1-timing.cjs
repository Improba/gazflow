const assert = require('node:assert/strict');

function summarize(days, durationMs) {
  assert.deepEqual(days.map(day => day.variant).sort(), ['nominal', 'outage', 'peak']);
  const within = (value, limit) => Number.isFinite(value) && value >= 0 && value <= limit;
  return {
    studies_ms: durationMs,
    within_budget: within(durationMs, 360000) && days.every(day =>
      day.status === 'converged' && day.time_s === 86400 &&
      within(day.elapsed_ms, 60000) && within(day.second_ms, 60000)),
    flagged: days.filter(day => day.issues.length > 0).length,
  };
}

module.exports = { summarize };
