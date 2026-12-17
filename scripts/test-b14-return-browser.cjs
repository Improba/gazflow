#!/usr/bin/env node
// Use a B14 ZIP already produced on the recipe instance and its original profile file.
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { readFile } = require('node:fs/promises');
const { isDeepStrictEqual } = require('node:util');
const { dirname, join } = require('node:path');

const label = { nominal: 'Nominal', peak: 'Pointe', outage: 'Indisponibilité' };
const front = process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000';
const token = process.env.GAZFLOW_B14_RETURN_TOKEN;
const stationId = 'CS02_N04_N05';
const machineId = 'T_CS2_M4_2';
const rpm = new Intl.NumberFormat('fr-FR', { minimumFractionDigits: 1, maximumFractionDigits: 1 });

async function serviceExport(log, archivePath, archiveHash, variant, digest) {
  const rows = (await readFile(log, 'utf8')).split(/\r?\n/)
    .filter(line => line.startsWith('F1-EXPORT ')).map(line => JSON.parse(line.slice('F1-EXPORT '.length)));
  const found = rows.filter(row => row.network === 'GasLib-11' && row.variant === variant && row.zip_sha256 === archiveHash);
  assert.equal(found.length, 1, 'Export JSON de référence de la variante manquant ou ambigu');
  const [{ export_sha256: hash, run }] = found;
  assert.match(hash, /^[a-f0-9]{64}$/);
  const raw = await readFile(join(dirname(archivePath), hash + '.json'));
  assert.equal(digest(raw), hash, 'Empreinte de l’export JSON différente');
  const result = JSON.parse(raw).result;
  assert.equal(result.run_id, run);
  return result;
}

function checkServiceSpeed(study, variant, result) {
  const station = study.conditions.stations[stationId];
  assert.equal(station.command, 'in_service');
  assert.equal(station.setpoint.quantity, 'speed_per_s');
  assert.equal(station.setpoint.machine_id, machineId);
  const profile = study.boundary_profiles.station_speed_per_s?.[stationId];
  assert.equal(Boolean(profile), variant === 'peak');
  if (profile) {
    assert.equal(profile.interpolation, 'linear');
    assert.deepEqual(profile.points.map(point => point.time_s), Array.from({ length: 25 }, (_, hour) => hour * 3600));
    assert.equal(profile.points[0].value, station.setpoint.value);
  }
  const { accepted_steps: steps, summary } = result;
  assert.equal(result.status, 'converged');
  assert.equal(result.last_accepted_time_s, 86400);
  assert.equal(summary.accepted_steps, steps.length);
  assert.ok(steps.length >= 288);
  for (const step of steps) {
    const time = step.time_s;
    assert.ok(time > 0 && time <= 86400);
    const observed = step.compressor_stations?.[stationId];
    assert.equal(observed?.mode, 'compression');
    const machines = observed.machines.filter(machine => machine.machine_id === machineId);
    assert.equal(machines.length, 1);
    let expected = station.setpoint.value;
    if (profile) {
      const left = Math.min(23, Math.floor(time / 3600));
      const lower = profile.points[left].value, upper = profile.points[left + 1].value;
      expected = lower + (upper - lower) * (time / 3600 - left);
    }
    assert.ok(Math.abs(machines[0].speed_per_s - expected) <= 1e-6,
      `${variant} à ${time} s : vitesse CS02 différente de la consigne`);
  }
  const margins = summary.stations?.[stationId]?.margins ?? [];
  assert.ok(margins.some(margin => margin.equation === 'setpoint' && margin.subject === machineId
    && margin.observed_steps === steps.length && margin.active_steps === steps.length && margin.violated_steps === 0),
  'Consigne CS02 non attestée sur les pas acceptés');
  return { samples: steps.length, profile };
}

async function main() {
  const zipPath = process.env.GAZFLOW_B14_RETURN_ZIP;
  const profilePath = process.env.GAZFLOW_B14_FILE;
  const variant = process.env.GAZFLOW_B14_RETURN_VARIANT;
  assert.ok(zipPath && profilePath && Object.hasOwn(label, variant), 'ZIP, profil .b14 et variante attendue requis');
  const bytes = await readFile(profilePath);
  const pack = JSON.parse(bytes);
  const service = pack.schema_version === 'gazflow-active-day/v3';
  const refined = process.env.GAZFLOW_B14_RETURN_PRECISE === '1';
  const tampered = process.env.GAZFLOW_B14_RETURN_TAMPERED;
  const digest = data => createHash('sha256').update(data).digest('hex');
  const archive = await readFile(zipPath);
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const errors = [];
  let matched = 0;
  const comparisons = [];
  const matching = request => new URL(request.url()).pathname.endsWith('/study/match') && request.method() === 'POST';
  page.on('request', request => { if (matching(request)) matched++; });
  page.on('response', response => { if (matching(response.request())) comparisons.push(response); });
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
  async function checkPicker() {
    const network = page.locator('.q-select').filter({ has: page.getByText('Réseau', { exact: true }) });
    const picker = page.locator('.day-panel');
    const control = picker.getByText('Précision renforcée (tolérance relative 1e-10)', { exact: true });
    const details = picker.locator('.day-details');
    const input = picker.locator('input[accept=".b14"]');
    async function selectNetwork(id) {
      if (await network.getByText(id, { exact: true }).isVisible()) return;
      await network.click();
      await page.getByRole('option', { name: id, exact: true }).click();
    }
    async function selectNominal() {
      await picker.getByRole('button', { name: 'Nominal', exact: true }).click();
      await details.getByText(/tolérance relative 1e-8/).waitFor();
    }
    await selectNetwork('GasLib-11');
    await picker.getByText('Journées avec compression', { exact: true }).click();
    await input.setInputFiles(profilePath);
    await selectNominal();
    await control.click();
    await details.getByText(/tolérance relative 1e-10/).waitFor();
    await page.getByRole('button', { name: 'Quitter B14 et réinitialiser le formulaire', exact: true }).click();
    await control.waitFor({ state: 'detached' });
    await selectNominal();
    await control.click();
    await details.getByText(/tolérance relative 1e-10/).waitFor();
    for (const id of ['GasLib-40', 'GasLib-135']) {
      await selectNetwork(id);
      await selectNominal();
      assert.equal(await control.count(), 0);
    }
    await selectNetwork('GasLib-11');
    await selectNominal();
    await control.click();
    await details.getByText(/tolérance relative 1e-10/).waitFor();
    await input.setInputFiles({ name: 'copie-modifiee.b14', mimeType: 'application/octet-stream',
      buffer: Buffer.concat([bytes, Buffer.from(' ')]) });
    await picker.getByText(/Empreinte B14 différente/).waitFor();
    assert.equal(await control.count(), 0);
    assert.equal(await details.count(), 0);
  }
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
    const sourceLog = service && process.env.GAZFLOW_SERVICE11_BROWSER_LOG;
    const originalResult = sourceLog
      ? await serviceExport(sourceLog, zipPath, digest(archive), variant, digest)
      : original ? JSON.parse(await readFile(original, 'utf8')).result : undefined;
    if (originalResult) {
      assert.notEqual(result.run_id, originalResult.run_id, 'Le rejeu doit créer un identifiant distinct');
      for (const field of ['model_stamp', 'status', 'reason', 'summary', 'initial_equilibrium', 'accepted_steps']) {
        assert.ok(isDeepStrictEqual(result[field], originalResult[field]), 'Écart avec le résultat transmis sur ' + field);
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

    const revision = result.model_stamp.network_sha256;
    const expected = pack.studies.find(item => item.variant === variant && item.network_sha256 === revision);
    assert.ok(expected, 'Variante attendue absente sur la révision archivée');
    const supportsPrecision = pack.schema_version === 'gazflow-active-day/v1' && expected.size === 11;
    if (refined) assert.ok(supportsPrecision, 'La précision renforcée exige une archive v1 de GasLib-11.');
    const batchCount = supportsPrecision ? 2 : 1;
    const expectedIndex = Object.keys(label).indexOf(variant);
    const endpoint = new URL('/api/v2/runs/' + encodeURIComponent(result.run_id) + '/study/match', front);
    const banner = page.locator('section.results .demo-banner').filter({ has: finished });
    const campaign = service ? 'B14-SERVICE' : pack.schema_version.endsWith('/v2') ? 'B14-BIS' : 'B14';
    const speed = service ? checkServiceSpeed(expected, variant, result) : undefined;
    async function checkIdentification(offset) {
      await attachment.setInputFiles(profilePath);
      await banner.getByText(campaign + ' · ' + label[variant], { exact: true }).waitFor();
      assert.equal(await banner.getAttribute('data-run'), result.run_id);
      assert.equal(await banner.getByTestId('b14-refined-solver').count(), Number(refined));
      assert.equal(matched, offset + batchCount);
      const submitted = [];
      for (const [index, response] of comparisons.slice(offset).entries()) {
        assert.ok(response.ok(), 'Comparaison du dossier refusée');
        assert.equal(response.url(), endpoint.href);
        const request = response.request().postDataJSON();
        assert.equal(request.expected_network_sha256, revision);
        assert.equal(request.candidates.length, 3);
        if (service) {
          for (const [i, name] of Object.keys(label).entries()) {
            const study = pack.studies.find(item => item.variant === name);
            assert.deepEqual(request.candidates[i].boundary_profiles, study.boundary_profiles);
            assert.deepEqual(request.candidates[i].initial.conditions, study.conditions);
            assert.deepEqual(request.candidates[i].solver_options, study.model.solver_options);
          }
        }
        const outcome = await response.json();
        assert.equal(outcome.network_sha256, revision);
        assert.deepEqual(outcome.matches, index === Number(refined) ? [expectedIndex] : []);
        submitted.push(request);
      }
      assert.equal(submitted.length, batchCount);
      if (supportsPrecision) {
        assert.deepEqual(submitted[1].candidates, submitted[0].candidates.map(candidate => ({
          ...candidate, solver_options: { ...candidate.solver_options, relative_tolerance: 1e-10 },
        })));
      }
      return submitted[0];
    }
    const submitted = await checkIdentification(0);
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
    if (expected.candidate_id) await banner.getByText('Réglage ' + expected.candidate_id, { exact: true }).waitFor();
    if (speed?.profile) {
      const values = speed.profile.points.map(point => point.value * 60);
      await finished.getByText(`${stationId} · Consigne horaire de ${machineId} de ${rpm.format(Math.min(...values))} à ${rpm.format(Math.max(...values))} tr/min.`,
        { exact: true }).waitFor();
    } else if (service) {
      assert.equal(await finished.getByText(/CS02_N04_N05 · Consigne horaire/).count(), 0);
    }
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
    await checkIdentification(batchCount);

    // The archive must match the exact boundary profiles even when the network is the same.
    const others = service && sourceLog
      ? [process.env.GAZFLOW_SERVICE11_B14_V1, process.env.GAZFLOW_SERVICE11_B14_V2]
      : [process.env.GAZFLOW_B14_RETURN_OTHER_FILE].filter(Boolean);
    assert.ok(others.every(Boolean), 'Fichiers des deux campagnes historiques requis');
    const rejectedCampaigns = [];
    let comparisonsExpected = 2 * batchCount;
    for (const other of others) {
      const alternate = await readFile(other);
      const alternatePack = JSON.parse(alternate);
      if (service) {
        assert.ok(['gazflow-active-day/v1', 'gazflow-active-day/v2'].includes(alternatePack.schema_version));
        assert.ok(alternatePack.studies.some(study => study.network_sha256 === revision));
      } else {
        assert.equal(expected.size, 40);
        assert.equal(alternatePack.schema_version, 'gazflow-active-day/' + (campaign === 'B14' ? 'v2' : 'v1'));
      }
      const extraBatches = service && alternatePack.schema_version === 'gazflow-active-day/v1' ? 2 : 1;
      await attachment.setInputFiles(other);
      await page.getByTestId('b14-replay-unidentified').filter({ hasText: /Aucune variante ne correspond/ }).waitFor();
      assert.equal(await finished.count(), 0);
      comparisonsExpected += extraBatches;
      assert.equal(matched, comparisonsExpected);
      for (const response of comparisons.slice(-extraBatches)) {
        assert.ok(response.ok());
        assert.equal(response.url(), endpoint.href);
        assert.deepEqual(await response.json(), { network_sha256: revision, matches: [] });
      }
      assert.equal(new URL(page.url()).searchParams.get('run'), result.run_id);
      rejectedCampaigns.push(alternatePack.schema_version);
      await checkIdentification(comparisonsExpected);
      comparisonsExpected += batchCount;
    }
    if (sourceLog) assert.deepEqual(rejectedCampaigns, ['gazflow-active-day/v1', 'gazflow-active-day/v2']);

    // A readable ZIP with only its duration altered must fail on the component digest.
    if (tampered) {
      await zipInput.setInputFiles(tampered);
      // Capture the reply on the real XHR. Intercepting the request can drop the
      // file Blob, and Chromium may evict a 400 response from the inspector.
      await page.evaluate(() => {
        const original = XMLHttpRequest.prototype.send;
        window.replayFailure = new Promise((resolve, reject) => {
          XMLHttpRequest.prototype.send = function (body) {
            if (body instanceof Blob) {
              XMLHttpRequest.prototype.send = original;
              this.addEventListener('loadend', () => {
                try {
                  resolve({ url: this.responseURL, status: this.status,
                    value: this.responseType === 'json' ? this.response : JSON.parse(this.responseText) });
                } catch (error) { reject(error); }
              }, { once: true });
            }
            return original.call(this, body);
          };
        });
      });
      const [mismatch] = await Promise.all([
        page.waitForResponse(replayResponse),
        page.getByRole('button', { name: 'Rejouer le ZIP', exact: true }).click(),
      ]);
      assert.equal(mismatch.status(), 400);
      await page.locator('.q-banner[role="alert"].bg-red-10').waitFor();
      const reply = await page.evaluate(() => Promise.race([
        window.replayFailure,
        new Promise((_, reject) => setTimeout(() => reject(new Error('Réponse XHR absente')), 5000)),
      ]));
      assert.equal(reply.status, mismatch.status());
      assert.equal(reply.url, mismatch.url());
      const failure = reply.value;
      assert.equal(failure.field, 'scenario.json');
      assert.equal(failure.reason, 'empreinte SHA-256 incorrecte');
      assert.ok(!Object.hasOwn(failure, 'run_id'));
      assert.equal(new URL(page.url()).searchParams.has('run'), false);
      assert.equal(await results.count(), 0);
      assert.equal(await finished.count(), 0);
      assert.equal(matched, comparisonsExpected);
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
    assert.equal(matched, comparisonsExpected);
    if (process.env.GAZFLOW_B14_RETURN_CHECK_PICKER === '1') {
      assert.equal(pack.schema_version, 'gazflow-active-day/v1', 'Le contrôle du formulaire attend le fichier v1.');
      await checkPicker();
    }
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ run: result.run_id, variant, campaign, status: result.status,
      network_sha256: revision, published_steps: result.accepted_steps.length,
      zip_sha256: digest(archive), file_sha256: digest(bytes), altered_duration_rejected: Boolean(tampered),
      other_campaign_rejected: rejectedCampaigns.length > 0,
      ...(service ? { rejected_campaigns: rejectedCampaigns, cs02_speed_samples: speed.samples,
        cs02_time_profile: Boolean(speed.profile) } : {}),
      profile_verified: true, trajectory_verified: Boolean(originalResult), denied,
      calendar_verified: Boolean(calendarPath), reload_verified: true, damaged_rejected: true }));
  } finally {
    await browser.close();
  }
}

if (require.main === module) main().catch(error => { console.error(error); process.exitCode = 1; });
module.exports = { checkServiceSpeed };
