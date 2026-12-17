#!/usr/bin/env node
// Use a B14 ZIP already produced on the recipe instance and its original profile file.
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { readFile } = require('node:fs/promises');
const { isDeepStrictEqual } = require('node:util');

const label = { nominal: 'Nominal', peak: 'Pointe', outage: 'Indisponibilité' };
const front = process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000';
const token = process.env.GAZFLOW_B14_RETURN_TOKEN;

async function main() {
  const zipPath = process.env.GAZFLOW_B14_RETURN_ZIP;
  const profilePath = process.env.GAZFLOW_B14_FILE;
  const variant = process.env.GAZFLOW_B14_RETURN_VARIANT;
  assert.ok(zipPath && profilePath && Object.hasOwn(label, variant), 'ZIP, profil .b14 et variante attendue requis');
  const bytes = await readFile(profilePath);
  const pack = JSON.parse(bytes);
  const tampered = process.env.GAZFLOW_B14_RETURN_TAMPERED;
  const digest = data => createHash('sha256').update(data).digest('hex');
  const archive = await readFile(zipPath);
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const errors = [];
  let matched = 0;
  const matching = request => new URL(request.url()).pathname.endsWith('/study/match') && request.method() === 'POST';
  page.on('request', request => { if (matching(request)) matched++; });
  page.on('pageerror', failure => errors.push(failure.message));
  page.setDefaultTimeout(Number(process.env.GAZFLOW_B14_TIMEOUT_MS || 180000));
  async function authenticate() {
    if (token) {
      await page.getByLabel('Jeton personnel').fill(token);
      await page.getByRole('button', { name: 'Ouvrir les études', exact: true }).click();
    }
  }
  const zipInput = page.locator('input[accept*=".zip"]');
  const replayResponse = item => new URL(item.url()).pathname === '/api/v2/studies/replay' && item.request().method() === 'POST';
  try {
    await page.goto(new URL('/transient', front).href);
    await authenticate();
    await zipInput.setInputFiles({ name: 'dossier.zip', mimeType: 'application/zip', buffer: archive });
    const [replay] = await Promise.all([
      page.waitForResponse(replayResponse),
      page.getByRole('button', { name: 'Rejouer le ZIP', exact: true }).click(),
    ]);
    assert.ok(replay.ok(), 'Rejeu refusé');
    const result = await replay.json();
    assert.ok(result.run_id && result.model_stamp.network_sha256);
    assert.equal(result.accepted_steps.length, result.accepted_step_count);
    const calendarPath = process.env.GAZFLOW_B14_RETURN_CALENDAR;
    if (calendarPath) {
      const expected = JSON.parse(await readFile(calendarPath, 'utf8'));
      assert.equal(result.status, expected.status);
      assert.equal(result.reason ?? null, expected.reason ?? null);
      assert.deepEqual(result.accepted_steps.map(step => step.time_s), expected.accepted_times_s);
    }
    const original = process.env.GAZFLOW_B14_RETURN_EXPORT;
    if (original) {
      const expected = JSON.parse(await readFile(original, 'utf8')).result;
      for (const field of ['model_stamp', 'status', 'reason', 'summary', 'initial_equilibrium', 'accepted_steps']) {
        assert.ok(isDeepStrictEqual(result[field], expected[field]), 'Écart avec le résultat transmis sur ' + field);
      }
    }
    const finished = page.getByTestId('b14-replay-identified');
    await page.getByText('Joindre le fichier .b14 transmis avec le dossier pour retrouver la variante et ses contrôles.').waitFor();
    assert.equal(await finished.count(), 0);

    const attachment = page.locator('.q-file').filter({ hasText: 'Fichier de consignes .b14 du dossier' }).locator('input[type=file]');
    await attachment.setInputFiles({
      name: 'copie-modifiee.b14', mimeType: 'application/octet-stream',
      buffer: Buffer.concat([bytes, Buffer.from(' ')]),
    });
    await page.getByTestId('b14-replay-unidentified').filter({ hasText: /Empreinte B14 différente/ }).waitFor();
    assert.equal(matched, 0);
    assert.equal(await finished.count(), 0);

    const [comparison] = await Promise.all([
      page.waitForResponse(item => matching(item.request())),
      attachment.setInputFiles(profilePath),
    ]);
    assert.ok(comparison.ok(), 'Comparaison du dossier refusée');
    const outcome = await comparison.json();
    assert.equal(matched, 1);
    const endpoint = new URL('/api/v2/runs/' + encodeURIComponent(result.run_id) + '/study/match', front);
    assert.equal(comparison.url(), endpoint.href);
    const submitted = comparison.request().postDataJSON();
    assert.equal(submitted.expected_network_sha256, result.model_stamp.network_sha256);
    assert.equal(submitted.candidates.length, 3);
    assert.equal(outcome.network_sha256, result.model_stamp.network_sha256);
    const denied = [];
    for (const role of ['READER', 'VALIDATOR']) {
      const restricted = process.env['GAZFLOW_B14_RETURN_' + role];
      if (!restricted) continue;
      const response = await fetch(endpoint, { method: 'POST', redirect: 'error',
        headers: { 'Content-Type': 'application/json', Authorization: 'Bearer ' + restricted },
        body: JSON.stringify(submitted) });
      assert.equal(response.status, 403, 'Refus attendu pour ' + role);
      assert.ok(!Object.hasOwn(await response.json(), 'matches'));
      denied.push(role);
    }
    const expected = pack.studies.find(item => item.variant === variant && item.network_sha256 === outcome.network_sha256);
    assert.ok(expected, 'Variante attendue absente sur la révision archivée');
    assert.deepEqual(outcome.matches, [Object.keys(label).indexOf(variant)]);
    const banner = page.locator('section.results .demo-banner').filter({ has: finished });
    const campaign = pack.schema_version.endsWith('/v2') ? 'B14-BIS' : 'B14';
    await banner.getByText(campaign + ' · ' + label[variant], { exact: true }).waitFor();
    if (expected.candidate_id) await banner.getByText('Réglage ' + expected.candidate_id, { exact: true }).waitFor();
    assert.equal(await banner.getAttribute('data-run'), result.run_id);
    if (process.env.GAZFLOW_B14_RETURN_NO_STEPS === '1') assert.equal(result.accepted_steps.length, 0);
    if (!result.accepted_steps.length) {
      assert.match(await banner.innerText(), /Aucun état publié/);
      assert.ok((await banner.innerText()).includes(result.reason));
      assert.equal(await page.getByRole('button', { name: 'Retenir comme référence', exact: true }).count(), 0);
    }
    // Reload must restore the archived run, including a refusal with no accepted step.
    assert.equal(new URL(page.url()).searchParams.get('run'), result.run_id);
    await page.reload();
    await authenticate();
    const results = page.locator('section.results');
    await results.getByText(result.run_id, { exact: false }).first().waitFor();
    assert.equal(await finished.count(), 0);
    if (!result.accepted_steps.length) assert.ok((await results.innerText()).includes(result.reason));
    await attachment.setInputFiles(profilePath);
    await banner.waitFor();
    assert.equal(await banner.getAttribute('data-run'), result.run_id);
    assert.equal(matched, 2);

    // A readable ZIP with only its duration altered must fail on the component digest.
    if (tampered) {
      await zipInput.setInputFiles(tampered);
      const [mismatch] = await Promise.all([
        page.waitForResponse(replayResponse),
        page.getByRole('button', { name: 'Rejouer le ZIP', exact: true }).click(),
      ]);
      assert.equal(mismatch.status(), 400);
      const failure = await mismatch.json();
      assert.equal(failure.field, 'scenario.json');
      assert.equal(failure.reason, 'empreinte SHA-256 incorrecte');
      assert.ok(!Object.hasOwn(failure, 'run_id'));
      await page.locator('.q-banner[role="alert"].bg-red-10').waitFor();
      assert.equal(new URL(page.url()).searchParams.has('run'), false);
      assert.equal(await results.count(), 0);
      assert.equal(await finished.count(), 0);
      assert.equal(matched, 2);
    }

    // Replacing a recognised archive with a damaged ZIP must not re-label the old result.
    await zipInput.setInputFiles({ name: 'tronque.zip', mimeType: 'application/zip',
      buffer: Buffer.from([0x50, 0x4b, 0x03, 0x04]) });
    const [failure] = await Promise.all([
      page.waitForResponse(replayResponse),
      page.getByRole('button', { name: 'Rejouer le ZIP', exact: true }).click(),
    ]);
    assert.equal(failure.status(), 400);
    await page.locator('.q-banner[role="alert"].bg-red-10').waitFor();
    assert.equal(new URL(page.url()).searchParams.has('run'), false);
    assert.equal(await results.count(), 0);
    assert.equal(await finished.count(), 0);
    assert.equal(matched, 2);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ run: result.run_id, variant, campaign, status: result.status,
      network_sha256: outcome.network_sha256, published_steps: result.accepted_steps.length,
      zip_sha256: digest(archive), file_sha256: digest(bytes), altered_duration_rejected: Boolean(tampered),
      profile_verified: true, trajectory_verified: Boolean(original), denied,
      calendar_verified: Boolean(calendarPath), reload_verified: true, damaged_rejected: true }));
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
