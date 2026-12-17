#!/usr/bin/env node
// Run against an isolated API with the three B14 networks installed.
// Use GAZFLOW_B14_ONLY=11 for the small case. The API persists real studies.
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { readFile, writeFile } = require('node:fs/promises');
const { join } = require('node:path');
const output = process.env.GAZFLOW_B14_ARCHIVES;
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');

const { summarize } = require('./f1-timing.cjs');
const { performance } = require('node:perf_hooks');
const { isDeepStrictEqual } = require('node:util');

function observeTerminals(page) {
  const streams = new Map();
  page.on('websocket', socket => {
    const match = new URL(socket.url()).pathname.match(/^\/api\/v2\/runs\/([^/]+)\/stream$/);
    if (!match) return;
    const run = decodeURIComponent(match[1]);
    const record = streams.get(run) ?? { count: 0, terminal: null, invalid: false };
    streams.set(run, record);
    socket.on('framereceived', ({ payload }) => {
      if (typeof payload !== 'string' || record.terminal) {
        record.invalid = true;
        return;
      }
      // The exact accepted trajectory is compared on both replays below.
      if (payload.includes('"status":"step_accepted"')) {
        record.count += 1;
        return;
      }
      try {
        const frame = JSON.parse(payload);
        if (frame.status === 'step_accepted') record.count += 1;
        else record.terminal = frame;
      } catch {
        record.invalid = true;
      }
    });
  });
  return result => {
    const stream = streams.get(result.run_id);
    streams.delete(result.run_id);
    if (!stream?.terminal || stream.invalid || stream.count !== result.accepted_step_count) return false;
    const fields = ['run_id', 'status', 'reason', 'model_stamp', 'units', 'summary', 'initial_equilibrium',
      'accepted_step_count', 'last_accepted_time_s', 'events', 'conditional_monitoring', 'delivery_audit', 'transport_cost'];
    return fields.every(key => isDeepStrictEqual(stream.terminal[key] ?? null, result[key] ?? null));
  };
}

const secondApi = process.env.GAZFLOW_B14_SECOND_API;
if (secondApi) {
  const local = new URL(secondApi);
  assert.ok(['localhost', '127.0.0.1', '[::1]'].includes(local.hostname) && local.protocol === 'http:');
  assert.ok(!local.username && !local.password && !local.search && !local.hash);
}
const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const button = (page, name) => page.getByRole('button', { name, exact: true });
const post = (page, path) => page.waitForResponse(item =>
  new URL(item.url()).pathname === '/api/v2/' + path && item.request().method() === 'POST');
const labels = { nominal: 'Nominal', peak: 'Pointe', outage: 'Indisponibilité' };
const number = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });
const tenth = new Intl.NumberFormat('fr-FR', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const quantityLabels = {
  speed_per_s: 'Vitesse', inlet_pressure_pa_abs: 'Pression d’aspiration',
  outlet_pressure_pa_abs: 'Pression de refoulement',
  inlet_mass_flow_kg_s: 'Débit massique à l’entrée', pressure_ratio: 'Rapport de compression',
};

async function checkCalibratedInputs(page, study, digest, campaign) {
  const form = page.locator('form').filter({ has: page.getByRole('heading', { name: /^Journée chargée · / }) });
  await form.getByText(campaign + ' · Réglage ' + study.candidate_id, { exact: true }).waitFor();
  await form.getByText(study.description, { exact: true }).waitFor();
  const commands = form.getByTestId('b14-station-command');
  assert.equal(await commands.count(), study.active.length);
  for (const id of study.active) {
    const station = study.conditions.stations[id];
    const [command] = await commands.filter({ hasText: id + ' · ' }).allTextContents();
    assert.ok(command?.includes(station.configuration_id) && command.includes(quantityLabels[station.setpoint.quantity]));
    const { quantity, value } = station.setpoint;
    if (quantity.endsWith('_pa_abs')) assert.ok(command.includes(number.format(value / 1e5) + ' bar abs'));
    else if (quantity === 'speed_per_s') {
      const speed = study.boundary_profiles.station_speed_per_s?.[id];
      assert.ok(command.includes((speed ? tenth : number).format(value * 60) + ' tr/min'));
    }
    else assert.ok(command.includes(number.format(value)));
  }
  const toggle = form.getByText('Consignes horaires et provenance', { exact: true });
  await toggle.click();
  await form.getByText(digest, { exact: true }).waitFor();
  const table = form.getByRole('table', { name: 'Consignes horaires B14' });
  assert.equal(await table.getByRole('row').count(), 26);
  const columns = (await table.getByRole('columnheader').allTextContents()).map(text => text.trim());
  const row = table.getByRole('row').filter({ has: page.getByRole('rowheader', { name: '6 h', exact: true }) });
  const values = await row.getByRole('cell').allTextContents();
  for (const [id, series] of Object.entries(study.boundary_profiles.pressure_pa_abs)) {
    const column = columns.indexOf(id + ' (bar abs)');
    assert.ok(column >= 2, 'Pression imposée absente pour ' + id);
    assert.equal(values[column - 1], number.format(series.points[6].value / 1e5));
  }
  for (const [id, series] of Object.entries(study.boundary_profiles.station_speed_per_s ?? {})) {
    const machine = study.conditions.stations[id].setpoint.machine_id;
    const column = columns.indexOf(id + ' · ' + machine + ' (tr/min)');
    assert.ok(column >= 3, 'Consigne de vitesse absente pour ' + id);
    assert.equal(values[column - 1], tenth.format(series.points[6].value * 60));
  }
  await toggle.click();
}

async function publishedRun(page, ticket, banner, exportsToKeep) {
  if (await banner.getAttribute('data-count') === '0') {
    const status = await banner.getAttribute('data-status');
    assert.ok(['not_converged', 'ill_posed'].includes(status), 'Statut sans état inattendu');
    assert.match(await banner.innerText(), /Aucun pas accepté sur 24 h/);
    assert.equal(await button(page, 'Retenir comme référence').count(), 0);
  }
  const response = await page.request.get(new URL('runs/' + encodeURIComponent(ticket.run_id) + '/export', api).href);
  assert.ok(response.ok(), 'Étude indisponible');
  const payload = await response.body();
  const { result } = JSON.parse(payload.toString('utf8'));
  if (exportsToKeep) exportsToKeep.push(payload);
  if (result.status === 'converged') {
    assert.equal(typeof result.initial_equilibrium?.is_equilibrium, 'boolean');
    const diagnostic = page.getByTestId('initial-equilibrium').last();
    await diagnostic.waitFor({ state: 'visible' });
    assert.ok((await diagnostic.innerText()).includes(result.initial_equilibrium.is_equilibrium
      ? 'Équilibre initial vérifié' : 'Départ hors équilibre'));
  }
  assert.equal(result.accepted_step_count, result.accepted_steps.length);
  assert.equal(result.model_stamp.network_sha256, ticket.model_stamp.network_sha256);
  return result;
}

async function replay(page, result, archives) {
  const [file] = await Promise.all([page.waitForEvent('download'), button(page, 'Dossier d’étude ZIP').click()]);
  const zip = await readFile(await file.path());
  await page.locator('input[accept*=".zip"]').setInputFiles({
    name: file.suggestedFilename(), mimeType: 'application/zip', buffer: zip,
  });
  const [response] = await Promise.all([post(page, 'studies/replay'), button(page, 'Rejouer le ZIP').click()]);
  assert.ok(response.ok(), 'Rejeu refusé');
  const second = await response.json();
  assert.notEqual(second.run_id, result.run_id);
  for (const field of ['model_stamp', 'status', 'reason', 'summary', 'initial_equilibrium', 'accepted_steps']) {
    assert.deepEqual(second[field], result[field], 'Écart au rejeu sur ' + field);
  }
  let secondMs = null;
  let coldId = null;
  if (secondApi) {
    const endpoint = new URL('studies/replay', secondApi.replace(/\/+$/, '') + '/');
    assert.notEqual(endpoint.origin, api.origin, 'Deux services distincts requis');
    const started = performance.now();
    const response = await page.request.post(endpoint.href, {
      headers: { 'Content-Type': 'application/zip' }, data: zip, maxRedirects: 0,
    });
    assert.ok(response.ok(), 'Réouverture sur le second serveur refusée');
    const cold = await response.json();
    for (const field of ['model_stamp', 'status', 'reason', 'summary', 'initial_equilibrium', 'accepted_steps']) {
      assert.deepEqual(cold[field], result[field], 'Écart sur le second serveur pour ' + field);
    }
    coldId = cold.run_id;
    secondMs = performance.now() - started;
  }
  if (output) archives.push(zip);
  return { replayId: second.run_id, coldId, second_ms: secondMs,
    zip_sha256: createHash('sha256').update(zip).digest('hex') };
}

async function main() {
  const bytes = await readFile(process.env.GAZFLOW_B14_FILE);
  const pack = JSON.parse(bytes);
  assert.ok(['gazflow-active-day/v1', 'gazflow-active-day/v2', 'gazflow-active-day/v3'].includes(pack.schema_version));
  const calibrated = pack.schema_version !== 'gazflow-active-day/v1';
  const service = pack.schema_version === 'gazflow-active-day/v3';
  const campaign = service ? 'B14-SERVICE' : 'B14-BIS';
  const file_sha256 = createHash('sha256').update(bytes).digest('hex');
  const source = { schema_version: pack.schema_version, file_sha256 };
  const sizes = process.env.GAZFLOW_B14_ONLY ? [Number(process.env.GAZFLOW_B14_ONLY)] : service ? [11] : [11, 40, 135];
  const browser = await chromium.launch({ headless: true });
  const page = await browser.newPage({ acceptDownloads: true });
  const errors = [];
  const terminalMatches = observeTerminals(page);
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(Number(process.env.GAZFLOW_B14_TIMEOUT_MS || 180000));
  try {
    for (const size of sizes) {
      const studies = pack.studies.filter(item => item.size === size);
      assert.equal(studies.length, 3);
      const network = 'GasLib-' + size;
      const days = [];
      const archives = [];
      const exportsToKeep = output && (size === 40 || service) ? [] : null;
      const opened = performance.now();
      await page.goto(new URL('/transient', front).href);
      const select = page.locator('.q-select').filter({ has: page.getByText('Réseau', { exact: true }) });
      await select.click();
      await page.getByRole('option', { name: network, exact: true }).click();
      await page.getByText('Journées avec compression', { exact: true }).click();
      const picker = page.locator('input[accept=".b14"]');
      await picker.setInputFiles({ name: 'modifie.b14', mimeType: 'application/octet-stream',
        buffer: Buffer.concat([bytes, Buffer.from(' ')]) });
      await page.getByText(/Empreinte B14 différente/).waitFor();
      assert.equal(await button(page, 'Nominal').isDisabled(), true);
      await picker.setInputFiles(process.env.GAZFLOW_B14_FILE);
      await page.getByText(/Révision vérifiée/).waitFor();
      let hasReference = false;
      for (const study of studies) {
        const name = labels[study.variant];
        await button(page, name).click();
        await page.getByRole('heading', { name: 'Journée chargée · ' + name }).waitFor();
        if (calibrated) await checkCalibratedInputs(page, study, file_sha256, campaign);
        if (service) {
          assert.equal(await page.getByText('Précision renforcée (tolérance relative 1e-10)', { exact: true }).count(), 0);
        }
        const first = study.variant === 'nominal';
        const clicked = performance.now();
        const [response] = await Promise.all([
          post(page, 'simulate/transient'),
          button(page, hasReference ? 'Calculer la variante' : 'Calculer la journée').click(),
        ]);
        assert.deepEqual(response.request().postDataJSON(), {
          network_id: network, duration_s: pack.duration_s, delivery: 'stream', ...(calibrated ? study.model : pack.model),
          initial: { method: 'steady', conditions: study.conditions }, boundary_profiles: study.boundary_profiles,
        });
        assert.ok(response.ok(), 'Démarrage refusé');
        const ticket = await response.json();
        assert.equal(ticket.model_stamp.network_sha256, study.network_sha256);
        const banner = page.locator('section.results .demo-banner[data-run="' + ticket.run_id + '"]');
        await banner.waitFor();
        const elapsedMs = performance.now() - clicked;
        const result = await publishedRun(page, ticket, banner, exportsToKeep);
        const issues = await page.locator('section.results .demo-banner li').allTextContents();
        if (result.status !== 'converged' || result.last_accepted_time_s !== 86400) {
          assert.ok(issues.some(issue => issue.includes('24 h')), 'Interruption non signalée');
        }
        if (first && result.accepted_steps.length) {
          await button(page, 'Retenir comme référence').click();
          hasReference = true;
        }
        const proof = await replay(page, result, archives);
        const row = { ...source, network, name, variant: study.variant, candidate_id: study.candidate_id, status: result.status,
          network_sha256: ticket.model_stamp.network_sha256, steps: result.accepted_step_count,
          terminal_matches: terminalMatches(result), equilibrium: result.initial_equilibrium?.is_equilibrium,
          time_s: result.last_accepted_time_s ?? null, elapsed_ms: elapsedMs, ...proof,
          linepack_kg: result.accepted_steps.at(-1)?.linepack_kg, run: ticket.run_id, issues };
        days.push(row);
        console.log(JSON.stringify(row));
      }
      const elapsed = performance.now() - opened - days.reduce((t, d) => t + (d.second_ms ?? 0), 0);
      console.log(JSON.stringify({ ...source, network, ...summarize(days, elapsed) }));
      // Preserve the files downloaded in this session outside the timed interval.
      for (const [index, bytes] of archives.entries()) {
        await writeFile(join(output, days[index].zip_sha256 + '.zip'), bytes, { flag: 'wx', mode: 0o600 });
      }
      // The exact API responses were already compared with both replays.
      // Keep them alongside the matching input archives for the station check.
      if (exportsToKeep) {
        assert.equal(exportsToKeep.length, days.length);
        for (const [index, bytes] of exportsToKeep.entries()) {
          const { variant, run, zip_sha256 } = days[index];
          const export_sha256 = createHash('sha256').update(bytes).digest('hex');
          await writeFile(join(output, export_sha256 + '.json'), bytes, { flag: 'wx', mode: 0o600 });
          console.log('F1-EXPORT ' + JSON.stringify({ network, variant, run, zip_sha256, export_sha256 }));
        }
      }
    }
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
  console.log('F1-COMPLETE ' + file_sha256);
}

main().catch(error => { console.error(error); process.exitCode = 1; });
