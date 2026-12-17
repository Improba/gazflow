const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { test } = require('node:test');
const { checkServiceSpeed } = require('../test-b14-return-browser.cjs');

const pack = JSON.parse(readFileSync(process.env.GAZFLOW_B14_FILE || 'service11.b14', 'utf8'));
const station = 'CS02_N04_N05';
const machine = 'T_CS2_M4_2';

function fixture(variant) {
  const study = pack.studies.find(item => item.variant === variant);
  const start = study.conditions.stations[station].setpoint.value;
  const profile = study.boundary_profiles.station_speed_per_s?.[station];
  const accepted_steps = Array.from({ length: 288 }, (_, index) => {
    const time_s = 300 * (index + 1);
    const k = Math.min(23, Math.floor(time_s / 3600));
    const after = time_s - k * 3600;
    const speed_per_s = profile ? (profile.points[k].value * (3600 - after)
      + profile.points[k + 1].value * after) / 3600 : start;
    return {
      time_s, compressor_stations: {
        [station]: { mode: 'compression', machines: [{ machine_id: machine, speed_per_s }] },
      },
    };
  });
  const margin = { equation: 'setpoint', subject: machine, observed_steps: 288, active_steps: 288, violated_steps: 0 };
  return {
    study, margin, result: { status: 'converged', last_accepted_time_s: 86400, accepted_steps, summary: {
      accepted_steps: 288, stations: { [station]: { margins: [margin] } },
    } },
  };
}

for (const variant of ['nominal', 'peak', 'outage']) {
  test(`reconnaît la consigne de CS02 sur la grille du témoin ${variant}`, () => {
    const { study, result } = fixture(variant);
    const observed = checkServiceSpeed(study, variant, result);
    assert.equal(observed.samples, 288);
    assert.equal(Boolean(observed.profile), variant === 'peak');
  });
}

test('distingue une rampe remplacée par une vitesse initiale constante', () => {
  const { study, result } = fixture('peak');
  for (const step of result.accepted_steps) {
    step.compressor_stations[station].machines[0].speed_per_s = study.conditions.stations[station].setpoint.value;
  }
  assert.throws(() => checkServiceSpeed(study, 'peak', result), /différente de la consigne/);
});

test('refuse une consigne plausible dont la marge ne couvre pas tous les pas', () => {
  const { study, result, margin } = fixture('peak');
  margin.active_steps--;
  assert.throws(() => checkServiceSpeed(study, 'peak', result), /non attestée/);
});
