#!/usr/bin/env node
// Run against an isolated API with an empty catalogue of runs.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const {join} = require('node:path');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const out = process.env.TUBE_STUDY_DIR;
const button = (page, name) => page.getByRole('button', { name, exact:true });

async function main() {
  assert.ok(out, 'TUBE_STUDY_DIR obligatoire');
  await fs.mkdir(out, {recursive:true});
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 980 }, acceptDownloads: true });
  const errors = [];
  let calls = 0;
  page.on('pageerror', e => errors.push(e.message));
  page.on('request', r => { if (r.url().endsWith('/studies/tube')) calls++; });
  page.setDefaultTimeout(20000);
  async function save(label, file, destination = file) {
    const download = page.waitForEvent('download');
    await button(page, label).click();
    const item = await download;
    assert.equal(item.suggestedFilename(), file);
    await item.saveAs(join(out, destination));
    return JSON.parse(await fs.readFile(join(out, destination)));
  }
  try {
    await page.goto(new URL('/transient',front).href);
    if (process.env.GAZFLOW_TUBE_TOKEN) {
      await page.getByLabel('Jeton personnel').fill(process.env.GAZFLOW_TUBE_TOKEN);
      await button(page, 'Ouvrir les études').click();
    }

    await page.getByText('Onde de détente en tube isolé', {exact:true}).click();
    const panel = page.getByTestId('tube-study');
    const report = panel.getByTestId('tube-report');
    const run = button(page, 'Calculer la détente');
    const field = key => panel.locator('input[data-testid="tube-'+key+'"], [data-testid="tube-'+key+'"] input');
    await run.click();
    await report.waitFor();
    assert.match(await report.innerText(), /310,598 ms/);
    const input = await save('Entrée du tube', 'tube.json');
    const data = await save('Rapport du tube', 'rapport-tube.json');
    assert.deepEqual(input, data.request);
    const ref = JSON.parse(await fs.readFile(join(__dirname, '../docs/science/validation/transient/e06/tube49/azote.json')));
    assert.deepEqual(input, ref);
    assert.equal(data.result.samples.length, 121);
    const readings = report.getByTestId('tube-sensor');
    assert.equal(await readings.count(),4);
    const slider = report.getByRole('slider');
    await slider.fill('0');
    assert.ok((await readings.allInnerTexts()).every(text => text.includes('Avant le front') && text.includes('51,3 bar abs')));
    await slider.fill('120');
    assert.ok((await readings.allInnerTexts()).every(text => text.includes('Après réflexion')));
    assert.match(await report.innerText(),/5,69495 kg/);
    await slider.fill('90');
    assert.match(await readings.first().innerText(),/Après réflexion/);
    assert.match(await readings.nth(1).innerText(),/Détente directe/);
    for (const width of [1440,390,320]) {
      await page.setViewportSize({width,height:width < 700 ? 1640 : 1100});
      await page.mouse.move(2,2);
      await report.evaluate(e => e.scrollIntoView({block:'center'}));
      await page.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth);
      await report.screenshot({path:join(out, 'tube-'+width+'.png'), animations:'disabled'});
    }
    await field('positions').fill('61,654');
    await report.waitFor({state:'hidden'});
    await run.click();
    await panel.getByRole('alert').getByText(/positions distinctes/).waitFor();
    assert.equal(calls,1);
    await field('positions').fill('123,308 ; 0');
    await field('opening').fill('10');
    await run.click();
    await report.waitFor();
    assert.equal(await readings.count(),2);
    assert.match(await readings.first().innerText(),/Hors fenêtre/);
    await slider.fill('120');
    assert.match(await readings.first().innerText(),/Avant le front/);
    assert.match(await readings.nth(1).innerText(),/Après réflexion/);
    assert.equal(calls,2);
    await button(page,'Recharger l’exemple azote').click();
    await report.waitFor({state:'hidden'});
    await page.setViewportSize({width:1440,height:1200});
    await button(page, 'Charger les capteurs SINTEF').click();
    await run.click();
    await report.waitFor();
    await slider.fill('120');
    await report.getByTestId('tube-comparison').waitFor();
    assert.match(await readings.nth(2).innerText(),/PT215 mesurée · 20,1335 bar/);
    const measured = await save('Rapport du tube', 'rapport-tube.json','rapport-sintef.json');
    assert.equal(measured.observations.doi,'10.5281/zenodo.3928227');
    assert.equal(measured.observations.taps[2].name,'PT215');
    assert.match(await readings.nth(2).innerText(),/Acier · 20,8/);
    assert.equal(measured.observations.taps[2].steel_drops_bar[50].toFixed(2),'20.82');
    await report.screenshot({path:join(out, 'mesures-tube.png'), animations:'disabled'});
    await slider.fill('0');
    await report.getByText(/Déplacer le curseur à partir/).waitFor();
    assert.ok(!(await readings.nth(2).innerText()).includes('PT215'));
    await field('initial').fill('52');
    await report.waitFor({state:'hidden'});
    await run.click();
    await report.waitFor();
    assert.equal(await report.getByTestId('tube-comparison').count(),0);
    assert.equal(calls,4);
    assert.deepEqual(errors,[]);
    console.log(JSON.stringify({calls,widths:[1440,390,320],offCenter:true,invalidSensorRefused:true}));
  } finally { await browser.close(); }
}

main().catch(e => { console.error(e); process.exitCode = 1; });
