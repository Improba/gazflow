#!/usr/bin/env node
// Run against an isolated API with an empty catalogue of runs.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const {join} = require('node:path');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const out = process.env.VESSEL_STUDY_DIR;
const button = (page, name) => page.getByRole('button', { name, exact:true });

async function main() {
  assert.ok(out, 'VESSEL_STUDY_DIR obligatoire');
  await fs.mkdir(out, {recursive:true});
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 980 }, acceptDownloads: true });
  const errors = [];
  let calls = 0;
  page.on('pageerror', e => errors.push(e.message));
  page.on('request', r => { if (r.url().endsWith('/studies/vessel')) calls++; });
  page.setDefaultTimeout(20000);
  async function save(label, file) {
    const download = page.waitForEvent('download');
    await button(page, label).click();
    const item = await download;
    assert.equal(item.suggestedFilename(), file);
    await item.saveAs(join(out, file));
    return JSON.parse(await fs.readFile(join(out, file)));
  }
  try {
    await page.goto(new URL('/transient',front).href);
    if (process.env.GAZFLOW_VESSEL_TOKEN) {
      await page.getByLabel('Jeton personnel').fill(process.env.GAZFLOW_VESSEL_TOKEN);
      await button(page, 'Ouvrir les études').click();
    }
    await page.getByText('Décharge de cuve', {exact:true}).click();
    const panel = page.getByTestId('vessel-study');
    const target = page.locator('input[data-testid="vessel-target"], [data-testid="vessel-target"] input');
    const report = panel.getByTestId('vessel-report');
    const run = button(page, 'Comparer les décharges');
    await run.click();
    await report.waitFor();
    assert.match(await report.innerText(), /19,832 s/);
    assert.match(await report.innerText(), /24,1656 s/);
    const input = await save('Entrée CLI', 'cuve.json');
    const data = await save('Rapport de cuve', 'rapport-cuve.json');
    assert.deepEqual(input, data.request);
    const ref = JSON.parse(await fs.readFile(join(__dirname, '../docs/science/validation/transient/e06/cuve/etude/air.json')));
    assert.deepEqual(input, ref);
    await report.getByRole('slider').fill('56');
    await report.getByText('Lire à 21 s').waitFor();
    for (const width of [1440, 390, 320]) {
      await page.setViewportSize({width,height:width < 700 ? 1450 : 1100});
      await page.mouse.move(2, 2);
      await report.evaluate(e => e.scrollIntoView({block:'center'}));
      await page.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth);
      await report.screenshot({path:join(out, 'cuve-'+width+'.png'), animations:'disabled'});
    }
    await target.fill('11');
    await report.waitFor({state:'hidden'});
    await run.click();
    await panel.getByRole('alert').getByText(/strictement comprise/).waitFor();
    assert.equal(calls,1);
    await target.fill('2');
    await page.locator('input[data-testid="vessel-duration"], [data-testid="vessel-duration"] input').fill('1');
    await run.click();
    await report.waitFor();
    assert.equal(await report.getByText('Cible non atteinte', {exact:true}).count(),2);
    assert.equal(calls,2);
    await page.setViewportSize({width:1440,height:1000});
    await button(page, 'Recharger l’exemple air').click();
    await panel.getByTestId('vessel-finite-exchange').click();
    await page.locator('input[data-testid="vessel-wall-conductance"], [data-testid="vessel-wall-conductance"] input').fill('20');
    await run.click();
    await report.waitFor();
    assert.equal(calls,3);
    assert.match(await report.innerText(), /Échange thermique fini/);
    assert.match(await report.innerText(), /Équilibre asymptotique/);
    const wall = await save('Entrée CLI', 'cuve.json');
    const wallReport = await save('Rapport de cuve', 'rapport-cuve.json');
    assert.deepEqual(wall, {...ref, wall_conductance_w_k:20});
    assert.deepEqual(wallReport.request, wall);
    assert.equal(wallReport.result.finite_exchange.samples.length,121);
    assert.deepEqual(wallReport.result.adiabatic, data.result.adiabatic);
    assert.deepEqual(wallReport.result.isothermal, data.result.isothermal);
    await report.getByRole('slider').fill('56');
    await report.getByText('Lire à 21 s').waitFor();
    for (const width of [1440, 390, 320]) {
      await page.setViewportSize({width,height:width < 700 ? 1450 : 1100});
      await page.mouse.move(2, 2);
      await report.evaluate(e => e.scrollIntoView({block:'center'}));
      await page.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth);
      await report.screenshot({path:join(out, 'cuve-paroi-'+width+'.png'), animations:'disabled'});
    }
    await page.setViewportSize({width:1440,height:1000});
    const writes = [];
    page.on('request', r => { if (r.method() === 'POST') writes.push(r.url()); });
    await page.getByText('Préparer un exercice de rupture', {exact:true}).click();
    const exercise = page.getByTestId('rupture-exercise');
    const location = exercise.getByTestId('rupture-location');
    await exercise.getByTestId('rupture-pipe').click();
    await page.locator('.q-menu .q-item').first().click();
    await location.waitFor();
    assert.match(await location.innerText(), /1 % de la section/);
    const file = await save('Exporter la fiche', 'exercice-rupture.json');
    assert.equal(file.purpose, 'geometry_only_no_simulation');
    assert.equal(file.exercise.route.length,1);
    assert.ok(file.exercise.distance_km > 0);
    await button(page, 'Effacer la fiche').click();
    await location.waitFor({state:'hidden'});
    const picker = exercise.locator('input[type=file]');
    await picker.setInputFiles(join(out, 'exercice-rupture.json'));
    await location.waitFor();
    await exercise.getByText(/Fiche relue/).waitFor();
    await exercise.evaluate(e => e.scrollIntoView({block:'center'}));
    await exercise.screenshot({path:join(out,'exercice.png'),animations:'disabled'});
    await picker.setInputFiles({name:'autre.json',mimeType:'application/json',
      buffer:Buffer.from(JSON.stringify({...file,network_sha256:'0'.repeat(64)}))});
    await exercise.getByText(/Fiche refusée/).waitFor();
    assert.match(await location.innerText(), /1 % de la section/);
    await page.setViewportSize({width:390,height:1300});
    await page.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth);
    await page.locator('input[data-testid="rupture-km"], [data-testid="rupture-km"] input').fill('0');
    await location.waitFor({state:'hidden'});
    assert.ok(await button(page,'Exporter la fiche').isDisabled());
    assert.deepEqual(writes,[]);
    const archive = process.env.GAZFLOW_REGISTERS_RESULT;
    if (archive) {
      await page.setViewportSize({width:1440,height:980});
      await page.locator('input[accept*=".zip"]').setInputFiles(archive);
      await button(page, 'Lire les résultats').click();
      const view = page.getByTestId('shift-review');
      await view.getByText('20 / 20', {exact:true}).waitFor();
      assert.equal(await view.getByTestId('shift-meter-discrepancies').count(),4);
      const row = view.locator('tbody tr').nth(4);
      assert.match(await row.innerText(), /Indéterminé/);
      assert.match(await row.innerText(), /Non désigné/);
      assert.match(await row.getByTestId('shift-meter-discrepancies').innerText(), /Amont/);
      await row.screenshot({path:join(out,'ecart.png')});
    }
    assert.deepEqual(errors,[]);
    console.log(JSON.stringify({calls, widths:[1440,390,320], surveillance:Boolean(archive)}));
  } finally {
    await browser.close();
  }
}
main().catch(e => { console.error(e); process.exitCode = 1; });
