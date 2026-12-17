#!/usr/bin/env node
/* Recette d’import GasLib-39 sur une base jetable, après installation du corpus externe. */
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const corpus = process.env.GAZFLOW_GASLIB39_DIR || path.join(__dirname, '../docs/testing/corpus/external/gaslib-39');
const stem = 'GasLib-39-v1-20231119';
const ids = ['CS_NW', 'CS_SE', 'CV_E', 'CV_NE_1', 'CV_NE_2', 'CV_W'];
const token = process.env.GAZFLOW_D06_EDITOR_TOKEN;
const button = (page, name) => page.getByRole('button', { name, exact: true });

async function load(page, label, file) {
  const field = page.locator('.q-file').filter({ has: page.getByText(label, { exact: true }) });
  await field.locator('input[type=file]').setInputFiles(file);
}

async function submit(page, index) {
  const scn = path.join(corpus, `${stem}_${String(index).padStart(2, '0')}.scn`);
  await load(page, 'Nomination .scn', scn);
  const [response] = await Promise.all([
    page.waitForResponse(item => new URL(item.url()).pathname === '/api/v2/networks/import'),
    button(page, 'Importer').click(),
  ]);
  const receipt = await response.json();
  assert.equal(response.status(), 201, JSON.stringify(receipt));
  assert.deepEqual(receipt.nomination_ids, [`GasLib_39_scenario_${String(index).padStart(2, '0')}`]);
  return receipt;
}

async function installSource(page) {
  await page.goto(new URL('/import', front).href);
  if (token) {
    await page.getByLabel('Jeton personnel').fill(token);
    await button(page, 'Ouvrir les études').click();
  }
  await load(page, 'Topologie .net', path.join(corpus, `${stem}.net`));
  await load(page, 'Catalogue de machines .cs', path.join(corpus, `${stem}.cs`));
  await page.getByLabel('Densité normale commune facultative', { exact: true }).fill('0.8');
  await page.getByRole('heading', { name: 'Minima d’entrée à vérifier' }).waitFor();
}

async function main() {
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const context = await browser.newContext({ acceptDownloads: true });
  const page = await context.newPage();
  page.setDefaultTimeout(30000);
  const errors = [];
  page.on('pageerror', failure => errors.push(failure.message));
  try {
    await installSource(page);
    assert.ok(await button(page, 'Importer').isDisabled());
    for (const id of ids) {
      const select = page.locator('.q-select').filter({ has: page.getByText(`Décision pour ${id}`, { exact: true }) });
      await select.click();
      const option = page.getByRole('option', { name: 'Confirmer 0 barg', exact: true });
      await option.click();
      // The portal for a closing Quasar menu may still display the same option.
      await option.waitFor({ state: 'detached' });
      await select.getByText('Confirmer 0 barg', { exact: true }).waitFor();
      const source = page.getByLabel(`Source pour ${id}`, { exact: true });
      await source.fill('Hypothèse de recette selon Gas.xsd');
      await source.blur();
    }
    assert.equal(await page.getByText('Borne appliquée 101325 Pa abs', { exact: true }).count(), ids.length);
    assert.ok(await button(page, 'Exporter la revue des minima').isEnabled());
    const [download] = await Promise.all([page.waitForEvent('download'), button(page, 'Exporter la revue des minima').click()]);
    const reviewBytes = await fs.readFile(await download.path());
    const review = JSON.parse(reviewBytes);
    assert.deepEqual(review.decisions.map(row => row.object).sort(), ids);
    assert.equal(review.atmosphere_pa_abs, 101325);
    const first = await submit(page, 1);
    const network = first.document;
    assert.deepEqual(first.applied.find(item => item.field === 'inlet_pressure_review')?.value, review);
    assert.deepEqual(first.applied.filter(item => item.field === 'pressureInMin' && item.source === 'review')
      .map(item => item.object).sort(), ids);
    for (const id of ids) {
      const element = network.network.edges.find(item => item.id === id);
      assert.equal(element.limits.inlet_min_pressure_pa_abs, 101325);
      assert.equal(element.limits.outlet_max_pressure_pa_abs, 1e7);
    }

    await installSource(page);
    const wrong = { ...review, net_sha256: 'f'.repeat(64) };
    await load(page, 'Ouvrir une revue des minima', { name: 'incompatible.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(wrong)) });
    await page.getByRole('alert').filter({ hasText: /autre empreinte/ }).waitFor();
    assert.ok(await button(page, 'Importer').isDisabled());
    await load(page, 'Ouvrir une revue des minima', { name: 'revue.json', mimeType: 'application/json', buffer: reviewBytes });
    for (let index = 2; index <= 10; index++) {
      const result = await submit(page, index);
      assert.equal(result.document.network_sha256, network.network_sha256);
      assert.deepEqual(result.applied, first.applied);
    }
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ réseau_sha256: network.network_sha256, bornes_retenues_pa_abs: 101325,
      nomenclature: ids, scénarios_importés: 10, mauvaise_empreinte_refusée: true }, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(-4300));
    process.exitCode = 1;
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
