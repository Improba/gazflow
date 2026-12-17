#!/usr/bin/env node
// Disposable loopback bench only. The client talks to the actual API, without route interception.
const assert = require('node:assert/strict');
const { readFile } = require('node:fs/promises');
const { resolve } = require('node:path');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
assert.ok(front.origin.startsWith('http://127.0.0.1:'), 'Banc jetable en boucle locale requis.');
const api = front.origin + '/api/v2';
const directory = process.env.D06_TEST_DIRECTORY;
const networkHash = 'ad7ffbbf4642d7cb1a57a41a7e076323b99abca934cef047791082d368f8ff33';

async function fixture(request, options) {
  const catalog = await request.get(api + '/networks', options);
  assert.ok(catalog.ok(), 'Accès au catalogue de banc requis.');
  for (const { id, node_count } of (await catalog.json()).networks) {
    if (node_count !== 2) continue;
    const response = await request.get(api + '/networks/' + encodeURIComponent(id), options);
    assert.ok(response.ok());
    if ((await response.json()).network_sha256 === networkHash) return id;
  }
  const net = await readFile(resolve(__dirname, '../docs/testing/corpus/synthetic/odre/conduite.net'));
  const imported = await request.post(api + '/networks/import', {
    ...options,
    multipart: { format: 'gaslib', atmosphere_pa_abs: '101325',
      net: { name: 'conduite.net', mimeType: 'application/xml', buffer: net } },
  });
  assert.equal(imported.status(), 201);
  const { document } = await imported.json();
  assert.equal(document.network_sha256, networkHash);
  return document.network_id;
}

async function main() {
  const token = directory && (await readFile(resolve(directory, 'editor.token'), 'ascii')).trim();
  const options = { maxRedirects: 0, headers: token ? { Authorization: 'Bearer ' + token } : {} };
  const browser = await chromium.launch({ headless: true });
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', failure => errors.push(failure.name));
    page.setDefaultTimeout(90000);
    const button = name => page.getByRole('button', { name, exact: true });
    const field = label => page.getByLabel(label, { exact: true });
    const id = await fixture(page.request, options);
    async function openStudy(runId) {
      const url = new URL('/transient', front);
      if (runId) url.searchParams.set('run', runId);
      await page.goto(url.href);
      if (token) {
        await page.getByLabel('Jeton personnel').fill(token);
        await button('Ouvrir les études').click();
      }
      await page.getByText('Chronologie des manœuvres', { exact: true }).waitFor();
      await page.locator('button[type="submit"]:enabled').filter({ hasText: 'Calculer la journée' }).waitFor();
      if (await page.getByRole('combobox', { name: 'Réseau', exact: true }).inputValue() !== id) {
        await page.locator('.q-select').filter({ has: page.getByText('Réseau', { exact: true }) }).click();
        await page.getByRole('option', { name: id, exact: true }).click();
      }
      await button('Charger la journée ODRÉ').waitFor();
      await field('Résultats à conserver').fill('1');
      await field('Durée').fill('10');
      await page.getByText('Options avancées', { exact: true }).click();
    }
    const model = {
      model_options: { eos: 'ideal_gas', friction: 'nikuradse' },
      solver_options: { integrator: 'implicit_euler', step_control: { adaptive: false, max_seconds: 10 } },
      closure: {
        temperature_k: 300, mole_fractions: { CH4: 1 }, max_cell_length_m: 1000,
        eos: { model: 'ideal_gas', cp_j_kg_k: 1750, specific_gas_constant_j_kg_k: 500 },
      },
    };
    async function calculate(input) {
      await field('Modèle et recettes d’injection (JSON)').fill(JSON.stringify(input));
      const [response] = await Promise.all([
        page.waitForResponse(item => item.url() === api + '/simulate/transient' && item.request().method() === 'POST'),
        button('Calculer la journée').click(),
      ]);
      const request = response.request().postDataJSON();
      assert.equal(request.network_id, id);
      assert.equal(request.delivery, token ? 'batch' : 'stream');
      return response;
    }
    async function refuse(invalid, detail) {
      const response = await calculate(invalid);
      assert.equal(response.status(), 400);
      const error = await response.json();
      assert.equal(error.field, 'request');
      assert.ok(error.reason.includes(detail));
      assert.equal(error.run_id, undefined);
      await page.getByRole('alert').filter({ hasText: error.reason }).waitFor();
      assert.equal(await page.locator('section.results').count(), 0);
      assert.equal(new URL(page.url()).searchParams.has('run'), false);
    }
    await openStudy();
    await refuse({ ...model, closure: { ...model.closure, phase: 'two_phase' } }, 'gaz monophasique');
    await field('Durée').fill('0.2');
    const response = await calculate(model);
    assert.equal(response.status(), token ? 200 : 202);
    const { run_id: runId } = await response.json();
    assert.ok(runId);
    const summary = page.locator('.summary-panel');
    await summary.getByText(/Aucun pas accepté\./).waitFor();
    await summary.getByText(/inverse CFL at tube\[1\]/).waitFor();
    const path = api + '/runs/' + encodeURIComponent(runId) + '/export';
    const archived = await page.request.get(path, { ...options, headers: { ...options.headers, Accept: 'application/json' } });
    assert.ok(archived.ok());
    const { result } = await archived.json();
    assert.equal(result.status, 'ill_posed');
    assert.equal(result.accepted_step_count, 0);
    assert.equal(result.last_accepted_time_s, null);
    assert.deepEqual(result.accepted_steps, []);

    await openStudy(runId);
    await summary.getByText(runId, { exact: false }).waitFor();
    await button('Résultat JSON').waitFor();
    await refuse({ ...model, events: [{ element_id: 'tube', time_s: 5, action: 'rupture' }] }, 'conduite intacte');
    const retained = await page.request.get(path, { ...options, headers: { ...options.headers, Accept: 'application/json' } });
    assert.ok(retained.ok(), 'Le précédent résultat doit rester dans les archives.');
    assert.deepEqual((await retained.json()).result, result);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ protected: !!token, refusals: 2, diagnostic: 'inverse CFL', acceptedSteps: 0 }));
  } finally {
    await browser.close();
  }
}

main().catch(error => { console.error(error); process.exitCode = 1; });
