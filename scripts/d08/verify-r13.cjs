#!/usr/bin/env node
// Offline R13 check. Run the existing strict D10 reader first, then bind its
// verdict to the extra files. Only the R13 sidecar uses compact JSON from Node.
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const { readFileSync, readdirSync } = require('node:fs');
const { join } = require('node:path');
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const digest = value => sha(JSON.stringify(value, (_key, item) =>
  item && typeof item === 'object' && !Array.isArray(item)
    ? Object.fromEntries(Object.keys(item).sort().map(key => [key, item[key]])) : item));

function read(directory, log) {
  const d10 = JSON.parse(execFileSync('python3', ['-B', '-c', [
    'import json, sys',
    'sys.path.insert(0,sys.argv[1])',
    'from recette import d08_browser',
    'print(json.dumps(d08_browser(sys.stdin.buffer.read(), require_replay=True)))',
  ].join('\n'), join(__dirname, '../d10')], { input: readFileSync(log), encoding: 'utf8' }));
  assert.equal(d10.status, 'verifie', d10.raison);
  const names = ['prevision-v1', 'prevision-v2', 'prevision-v2-modifiee', 'etat-61s',
    'dossier-v1', 'dossier-apres', 'refus'];
  assert.deepEqual(readdirSync(directory).sort(), [...names, 'controle'].map(name => name + '.json').sort());
  const checksums = {};
  const files = {};
  for (const name of [...names, 'controle']) {
    const bytes = readFileSync(join(directory, name + '.json'));
    files[name] = JSON.parse(bytes.toString('utf8'));
    assert.ok(bytes.equals(Buffer.from(JSON.stringify(files[name]))), name);
    if (name !== 'controle') checksums[name] = sha(bytes);
  }
  assert.deepEqual(files.controle, {
    schema: 'gazflow-d08-r13/v1', sha256: checksums, resume_sha256: digest(d10.preuve),
  });
  return { files, summary: d10.preuve };
}

function check(files, summary) {
  const dossier = files['dossier-v1'];
  assert.deepEqual(files['dossier-apres'], dossier);
  const { plan, executions } = dossier;
  const { initial, forecast, variants, nominations } = plan;
  const start = Date.parse(initial.time_utc);
  const decision = Date.parse(initial.estimation.decision_utc);
  const age = state => state.estimation.pressure_age_ms + decision - start;
  assert.equal(initial.schema_version, 'gazflow-plan-initial/d08-v1');
  assert.equal(start, 108000000);
  assert.equal(decision, start);
  assert.ok(Date.parse(initial.estimation.processed_utc) <= decision);
  assert.ok(Date.parse(initial.estimation.valid_through_utc) >= decision);
  assert.equal(age(initial), 60000);
  const stale = structuredClone(initial);
  stale.estimation.pressure_age_ms += 1000;
  assert.deepEqual(files['etat-61s'], stale);
  assert.equal(age(stale), 61000);
  assert.equal(plan.useD03ForNominatedNodes, true);
  assert.deepEqual(nominations.map(row => row.id), ['D08-J-v1', 'D08-J1-v1']);
  assert.deepEqual(variants.map(row => row.nomination.id), ['D08-J1-v2']);
  assert.equal(variants[0].nomination.issued_at_utc, initial.estimation.decision_utc);
  assert.equal(plan.cut_s, 86400);
  assert.deepEqual(files['prevision-v1'], forecast);
  assert.equal(forecast.network_sha256, summary.réseau_sha256);
  assert.equal(forecast.id, 'D03-D08-test');
  assert.equal(Date.parse(forecast.issued_at_utc), start);
  const slots = forecast.nodes.outlet.slots;
  assert.equal(slots.length, 48);
  const rate = initial.initial.conditions.mass_injection_kg_s.outlet;
  const points = slots.map((slot, hour) => {
    assert.equal(Date.parse(slot.start_utc), start + hour * 3600000);
    assert.equal(Date.parse(slot.last_input_receipt_utc), start);
    const value = hour ? rate - .01 : rate;
    assert.equal(slot.prediction_mwh_pcs_0c, -64 * value);
    return { time_s: hour * 3600, value };
  });
  const future = structuredClone(forecast);
  future.id += '-v2';
  future.issued_at_utc = new Date(decision + 1000).toISOString().replace('.000Z', 'Z');
  future.nodes.outlet.slots.shift();
  assert.deepEqual(files['prevision-v2'], future);
  future.nodes.outlet.slots[0].prediction_mwh_pcs_0c += 8;
  assert.deepEqual(files['prevision-v2-modifiee'], future);
  const emission = 'La prévision doit être émise au plus tard au début de J.';
  assert.deepEqual(files.refus, [emission, 'État estimé périmé ou publié après la décision.', emission]);
  assert.equal(executions.length, 2);
  const [reference, proposal] = executions;
  for (const entry of executions) {
    const source = 'D08 · ' + digest({ plan, selected_variant: entry.variantId ?? null });
    assert.equal(entry.request.calendar_origin.source, source);
    assert.equal(entry.outcome.complete, true);
  }
  assert.deepEqual(reference.request.boundary_profiles.mass_injection_kg_s.outlet.points, points);
  assert.deepEqual(proposal.request.boundary_profiles.mass_injection_kg_s.outlet.points,
    [...points.slice(0, 24), { time_s: 86400, value: rate - .02 }]);
  assert.equal(proposal.variantId, variants[0].id);
  assert.equal(proposal.request.calendar_origin.source, summary.plan_proposé);
  assert.equal(proposal.decisionRunId, summary.archive);
  assert.equal(proposal.id, summary.rejeu_proposition.calcul_id);
  assert.equal(proposal.variantId, summary.rejeu_proposition.variante_id);
  assert.equal(digest(proposal.report.summary), summary.rejeu_proposition.bilan_sha256);
  return { dossier_sha256: digest(dossier), archivé: summary.archive, rejeux: summary.rejeu_proposition.exécutions,
    prévision: forecast.id, émission_refusée: future.issued_at_utc, âge_ms: [age(initial), age(stale)] };
}

if (require.main === module) {
  assert.equal(process.argv.length, 4, 'node scripts/d08/verify-r13.cjs REPERTOIRE_R13 JOURNAL_D08');
  const { files, summary } = read(process.argv[2], process.argv[3]);
  console.log(JSON.stringify(check(files, summary)));
}
