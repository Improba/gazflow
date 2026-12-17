#!/usr/bin/env node
// Run against an isolated API with the three B14 networks installed.
// Use GAZFLOW_B14_ONLY=11 for the small case. The API persists real studies.
const assert = require('node:assert/strict');
const { readFile } = require('node:fs/promises');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');

const { summarize } = require('./f1-timing.cjs');
const { performance } = require('node:perf_hooks');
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

async function publishedRun(page, ticket, banner) {
  if (await banner.getAttribute('data-count') === '0') {
    const status = await banner.getAttribute('data-status');
    assert.ok(['not_converged', 'ill_posed'].includes(status), 'Statut sans état inattendu');
    assert.match(await banner.innerText(), /Aucun pas accepté sur 24 h/);
    assert.equal(await button(page, 'Retenir comme référence').count(), 0);
  }
  const response = await page.request.get(new URL('runs/' + encodeURIComponent(ticket.run_id) + '/export', api).href);
  assert.ok(response.ok(), 'Étude indisponible');
  const { result } = await response.json();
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

async function replay(page, result) {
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
  return { replayId: second.run_id, coldId, second_ms: secondMs };
}

async function main() {
  const bytes = await readFile(process.env.GAZFLOW_B14_FILE);
  const pack = JSON.parse(bytes);
  const sizes = process.env.GAZFLOW_B14_ONLY ? [Number(process.env.GAZFLOW_B14_ONLY)] : [11, 40, 135];
  const browser = await chromium.launch({ headless: true });
  const page = await browser.newPage({ acceptDownloads: true });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(Number(process.env.GAZFLOW_B14_TIMEOUT_MS || 180000));
  try {
    for (const size of sizes) {
      const studies = pack.studies.filter(item => item.size === size);
      assert.equal(studies.length, 3);
      const network = 'GasLib-' + size;
      const days = [];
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
        const first = study.variant === 'nominal';
        const clicked = performance.now();
        const [response] = await Promise.all([
          post(page, 'simulate/transient'),
          button(page, hasReference ? 'Calculer la variante' : 'Calculer la journée').click(),
        ]);
        assert.deepEqual(response.request().postDataJSON(), {
          network_id: network, duration_s: pack.duration_s, delivery: 'stream', ...pack.model,
          initial: { method: 'steady', conditions: study.conditions }, boundary_profiles: study.boundary_profiles,
        });
        assert.ok(response.ok(), 'Démarrage refusé');
        const ticket = await response.json();
        assert.equal(ticket.model_stamp.network_sha256, study.network_sha256);
        const banner = page.locator('section.results .demo-banner[data-run="' + ticket.run_id + '"]');
        await banner.waitFor();
        const elapsedMs = performance.now() - clicked;
        const saved = await publishedRun(page, ticket, banner);
        const result = saved;
        const issues = await page.locator('section.results .demo-banner li').allTextContents();
        if (result.status !== 'converged' || result.last_accepted_time_s !== 86400) {
          assert.ok(issues.some(issue => issue.includes('24 h')), 'Interruption non signalée');
        }
        if (first && result.accepted_steps.length) {
          await button(page, 'Retenir comme référence').click();
          hasReference = true;
        }
        const proof = await replay(page, result);
        const row = { network, name, variant: study.variant, status: result.status,
          time_s: result.last_accepted_time_s, elapsed_ms: elapsedMs, ...proof,
          linepack_kg: result.accepted_steps.at(-1)?.linepack_kg, run: ticket.run_id, issues };
        days.push(row);
        console.log(JSON.stringify(row));
      }
      const elapsed = performance.now() - opened - days.reduce((t, d) => t + (d.second_ms ?? 0), 0);
      console.log(JSON.stringify({ network, ...summarize(days, elapsed) }));
    }
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
