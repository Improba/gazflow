#!/usr/bin/env node
// Lecture du vrai rapport du lecteur, sans soumettre de simulation.
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { readFile } = require('node:fs/promises');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const digest = bytes => createHash('sha256').update(bytes).digest('hex');
const plain = text => String(text).replace(/\s+/gu, ' ').trim();
const format = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });
const number = value => plain(format.format(value));
const button = (page, name) => page.getByRole('button', { name, exact: true });

async function main() {
  assert.ok(['http:', 'https:'].includes(front.protocol) && ['127.0.0.1', 'localhost', '[::1]'].includes(front.hostname),
    'Instance locale de recette requise.');
  const { GAZFLOW_PLAN49_PROOF: path, GAZFLOW_PLAN49_SHA256: expected, GAZFLOW_PLAN49_TOKEN: token } = process.env;
  assert.ok(path && /^[a-f0-9]{64}$/.test(expected || ''), 'Fournir le rapport du lecteur et son SHA-256 annoncé.');
  const bytes = await readFile(path);
  assert.equal(digest(bytes), expected);
  const proof = JSON.parse(bytes);
  assert.equal(proof.schema_version, 'gazflow-plan49-review/v1');
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ locale: 'fr-FR' });
    const failures = [], mutations = [];
    page.on('pageerror', failure => failures.push(failure.message));
    page.on('request', request => {
      const path = new URL(request.url()).pathname;
      if (path.startsWith('/api/v2/') && request.method() !== 'GET' && request.method() !== 'HEAD') mutations.push(path);
    });
    await page.goto(new URL('/transport-plan', front).href);
    if (token) {
      await page.getByLabel('Jeton personnel').fill(token);
      await button(page, 'Ouvrir les études').click();
    }
    await page.getByRole('heading', { name: 'Plan de transport J/J+1', exact: true }).waitFor();
    const cut = page.getByLabel('Instant de renomination', { exact: true });
    await cut.fill('3600');
    const openPlan = page.getByText('Ouvrir un dossier de plan', { exact: true });
    await openPlan.waitFor();
    await page.getByText('Comparer deux plans sur 49 h', { exact: true }).click();
    const seal = page.getByLabel('Empreinte SHA-256 transmise', { exact: true });
    const file = page.locator('.q-file').filter({ has: page.getByText('Rapport de comparaison 49 h', { exact: true }) })
      .locator('input[type=file]');
    const panel = page.getByRole('region', { name: 'Comparaison du transport sur 49 h' });
    const load = button(page, 'Lire le rapport 49 h');
    const attach = buffer => file.setInputFiles({ name: 'rapport-49h.json', mimeType: 'application/json', buffer });

    await seal.fill(expected);
    await attach(bytes);
    await load.click();
    await panel.waitFor();
    const stocks = panel.getByRole('row', { name: /^Stock final/ }).getByRole('cell');
    assert.deepEqual((await stocks.allTextContents()).map(plain), [number(proof.runs.A.final_kg), number(proof.runs.B.final_kg)]);
    const delta = (proof.stock_delta_kg > 0 ? '+' : '') + number(proof.stock_delta_kg);
    assert.ok(plain(await panel.getByText(/Différence de stock final/).innerText()).includes(delta + ' kg'));
    await panel.getByText(/Le 26 octobre, 2 h survient deux fois/).waitFor();
    assert.deepEqual(await panel.locator('time').evaluateAll(nodes => nodes.map(node => node.dateTime)),
      [proof.calendar.start_utc, proof.calendar.j1_utc, proof.calendar.end_utc]);
    const coverage = plain(await panel.getByText(/Service vérifié sur/).innerText());
    assert.ok(coverage.includes(number(proof.service.client_hours) + ' masses horaires'));
    assert.ok(coverage.includes(number(proof.service.client_instants) + ' débits en fin de pas'));
    await panel.getByText(/Coût indisponible/).waitFor();
    await panel.getByText('Provenance du rapport', { exact: true }).click();
    await panel.getByText(proof.network_sha256, { exact: true }).waitFor();
    await panel.getByText(proof.journals_sha256.first, { exact: true }).waitFor();

    await attach(Buffer.concat([bytes, Buffer.from('\n')]));
    await panel.waitFor({ state: 'detached' });
    await load.click();
    await page.getByRole('alert').filter({ hasText: /diffère de l’empreinte/ }).waitFor();
    assert.equal(await panel.count(), 0);

    const altered = Buffer.from(JSON.stringify({ ...proof, stock_delta_kg: proof.stock_delta_kg + 1 }));
    await seal.fill(digest(altered));
    await attach(altered);
    await load.click();
    await page.getByRole('alert').filter({ hasText: /différence de stock incohérente/ }).waitFor();
    assert.equal(await panel.count(), 0);

    await seal.fill(expected);
    await attach(bytes);
    await load.click();
    await panel.waitFor();
    await seal.fill('');
    await panel.waitFor({ state: 'detached' });
    assert.equal(await cut.inputValue(), '3600');
    await openPlan.waitFor();
    assert.deepEqual(mutations, []);
    assert.deepEqual(failures, []);
    console.log(JSON.stringify({ sha256: expected, stock_delta_kg: proof.stock_delta_kg,
      client_hours: proof.service.client_hours, client_instants: proof.service.client_instants,
      modified_bytes_refused: true, inconsistent_report_refused: true, plan_unchanged: true }));
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
