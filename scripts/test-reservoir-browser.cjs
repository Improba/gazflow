#!/usr/bin/env node
// Front et API réels en boucle locale. Le portefeuille d’études reste autonome.
const assert = require('node:assert/strict');
const { readFile } = require('node:fs/promises');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const editor = process.env.GAZFLOW_D06_EDITOR_TOKEN;
const reader = process.env.GAZFLOW_D06_READER_TOKEN;
const endpoint = '/api/v2/studies/reservoir';
const button = (page, name) => page.getByRole('button', { name, exact: true });

async function open(page, token) {
  await page.goto(new URL('/transient', front).href);
  if (token) {
    await page.getByLabel('Jeton personnel').fill(token);
    await button(page, 'Ouvrir les études').click();
  }
  await page.getByText('Autonomie d’un réservoir', { exact: true }).click();
  await page.getByText(/Étude autonome d’un réservoir idéal/).waitFor();
}

async function run(page, status = 200) {
  const [response] = await Promise.all([
    page.waitForResponse(item => new URL(item.url()).pathname === endpoint && item.request().method() === 'POST'),
    button(page, 'Calculer la tenue').click(),
  ]);
  assert.equal(response.status(), status, await response.text());
  return { request: response.request().postDataJSON(), result: await response.json() };
}

async function main() {
  assert.ok(front.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(front.hostname)
    && !front.username && !front.password && !front.search && !front.hash, 'Une installation locale jetable est requise');
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ viewport: { width: 390, height: 844 }, acceptDownloads: true });
    page.setDefaultTimeout(30_000);
    const errors = [];
    page.on('pageerror', failure => errors.push(failure.message));
    await open(page, editor);
    await button(page, 'Charger le témoin R05').click();
    const first = await run(page);
    assert.equal(first.request.initial_inventory_kg, 18_000);
    assert.deepEqual(first.request.phases, [{ duration_s: 4000, injection_kg_s: 2, withdrawal_kg_s: 5 }]);
    assert.equal(first.request.envelope[0].inventory_kg, 7200);
    const heading = page.getByRole('heading', { name: 'Résultat du réservoir autonome', exact: true });
    await heading.waitFor();
    await page.waitForFunction(() => document.activeElement?.textContent?.trim() === 'Résultat du réservoir autonome');
    assert.equal(await page.getByTestId('reservoir-hold').getAttribute('data-seconds'), '3600');
    assert.equal(await page.getByTestId('reservoir-variation').getAttribute('data-kg'), '-10800');
    assert.equal(await page.getByTestId('reservoir-deficit').getAttribute('data-kg'), '1200');
    assert.match(await page.getByTestId('reservoir-contact').innerText(), /Saturation du stock.*Plancher de stock/s);
    assert.equal(first.result.first_constraint.time_s, 3600);
    assert.equal(first.result.phases[0].unserved_withdrawal_kg, 1200);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1));

    const [download] = await Promise.all([page.waitForEvent('download'), button(page, 'Exporter le dossier réservoir').click()]);
    const bytes = await readFile(await download.path());
    const dossier = JSON.parse(bytes);
    assert.equal(dossier.schema_version, 'gazflow-reservoir-study/v1');
    assert.deepEqual(dossier.request, first.request);
    assert.deepEqual(dossier.result, first.result);
    await page.getByLabel('Soutirage demandé · phase 1', { exact: true }).fill('2');
    await heading.waitFor({ state: 'detached' });
    const balanced = await run(page);
    assert.equal(balanced.result.first_constraint, null);
    await page.getByText(/Au moins 4[\s\u202f]000 s/).waitFor();
    assert.equal(await page.getByTestId('reservoir-hold').getAttribute('data-seconds'), '4000');
    assert.equal(await page.getByTestId('reservoir-variation').getAttribute('data-kg'), '0');
    assert.equal(await page.getByTestId('reservoir-deficit').getAttribute('data-kg'), '0');

    const importer = page.locator('.q-file').filter({
      has: page.getByText('Rouvrir les paramètres du réservoir', { exact: true }),
    }).locator('input[type=file]');
    await importer.setInputFiles({ name: 'dossier.json', mimeType: 'application/json', buffer: bytes });
    await page.getByRole('status').filter({ hasText: /Paramètres relus/ }).waitFor();
    assert.equal(await heading.count(), 0);
    assert.equal(await page.getByLabel('Soutirage demandé · phase 1', { exact: true }).inputValue(), '5');
    const rerun = await run(page);
    assert.deepEqual(rerun.request, first.request);
    assert.deepEqual(rerun.result, first.result);

    await page.getByLabel('Volume fixe', { exact: true }).fill('1e-300');
    const refused = await run(page, 400);
    assert.match(refused.result.reason, /floating-point range/);
    await page.getByRole('alert').filter({ hasText: 'reservoir' }).waitFor();
    assert.equal(await heading.count(), 0);
    assert.equal(await button(page, 'Exporter le dossier réservoir').count(), 0);
    assert.deepEqual(errors, []);

    if (reader) {
      const readPage = await browser.newPage();
      await open(readPage, reader);
      assert.equal(await button(readPage, 'Calculer la tenue').isDisabled(), true);
      const denied = await readPage.request.post(new URL(endpoint, front).href, {
        data: first.request, headers: { Authorization: 'Bearer ' + reader }, maxRedirects: 0,
      });
      assert.equal(denied.status(), 403);
    }

    console.log(JSON.stringify({ modele: 'réservoir idéal autonome', contact_s: 3600, deficit_kg: 1200,
      horizon_equilibre_s: 4000, echeance_equilibree: balanced.result.first_constraint === null,
      dossier_relu_et_rejoue: true, refus_numerique: true, lecture_interdite_calcul: Boolean(reader) }));
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
