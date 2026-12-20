#!/usr/bin/env node
// Run against an isolated, unprotected API with a matching client.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const crypto = require('node:crypto');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const out = process.env.PIPE_STUDY_DIR;
const button = (page, name) => page.getByRole('button', { name, exact: true });
const field = (page, name, value) => page
  .locator(`input[data-testid="pipe-${name}"], [data-testid="pipe-${name}"] input`)
  .fill(String(value));
const hash = data => crypto.createHash('sha256').update(data).digest('hex');

async function save(name, value) {
  const data = JSON.stringify(value);
  await fs.writeFile(path.join(out, name), data, {flag: 'wx'});
  console.log('PIPE ' + JSON.stringify({name, sha256: hash(data)}));
}

async function main() {
  assert.ok(out, 'PIPE_STUDY_DIR obligatoire');
  await fs.mkdir(out, { recursive: true });
  const raw = await fs.readFile(path.join(__dirname, '../docs/science/validation/transient/r03-web/contract.json'));
  assert.equal(hash(raw), '72c850d1e328918086f38453936b688a30879f4d6b931dac914468ecb8a034a4');
  const c = JSON.parse(raw);
  const browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 1440, height: 980 }, acceptDownloads: true });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.setDefaultTimeout(15000);
  try {
    await page.goto(new URL('/transient',front).href);
    await page.getByText('Fermeture sur une conduite isolée',{exact:true}).click();
    await button(page, 'Charger l’exemple de fermeture').click();
    for (const [cells, dt] of c.grids) {
      await field(page, 'cells', cells);
      await field(page, 'max-step', dt);
      for (const [tag, threshold] of [['close', c.close_below_pa], ['open', c.unreachable_below_pa]]) {
        const name = cells + '-' + tag;
        await field(page, 'closure-pressure', threshold/100000);
        await page.getByTestId('pipe-action').waitFor({state:'hidden'});
        const pending = page.waitForResponse(r => r.url().endsWith('/api/v2/studies/characteristic-pipe')
                                                 && r.request().method() === 'POST');
        await button(page,'Calculer la conduite isolée').click();
        const response = await pending;
        if (!response.ok()) throw Error(await response.text());
        const request = response.request().postDataJSON();
        const result = await response.json();
        assert.equal(result.method, 'isolated_characteristic_pipe/v1');
        assert.equal(request.cells,cells);
        assert.equal(request.max_step_s,dt);
        assert.equal(request.closure.kind,'below');
        assert.ok(Math.abs(request.closure.outlet_pa-threshold)<1e-6);
        assert.equal(result.action_s,tag==='close'?Math.ceil(c.crossing_s/dt)*dt:null);
        const shown = {};
        for (const key of ['pressure-minimum','pressure-verdict','action','initial-stock','final-stock']) {
          const value = page.getByTestId('pipe-'+key);
          await value.waitFor();
          shown[key] = (await value.innerText()).trim();
          assert.ok(shown[key]);
        }
        const attr = (id, name) => page.getByTestId('pipe-'+id).getAttribute('data-'+name);
        const minimum = result.samples.reduce((a,b) => a.outlet_pa <= b.outlet_pa ? a : b);
        assert.equal(Number(await attr('pressure-minimum','pa')),minimum.outlet_pa);
        assert.equal(Number(await attr('pressure-minimum','seconds')),minimum.t);
        assert.equal(Number(await attr('initial-stock','kg')),result.initial_mass_kg);
        assert.equal(Number(await attr('final-stock','kg')),result.samples.at(-1).mass);
        assert.equal(await attr('pressure-verdict','compliant'),'false');
        assert.ok(Math.abs(Number(await attr('pressure-verdict','margin-pa'))-(minimum.outlet_pa-c.minimum_pa))<1e-6);
        const breach = result.samples.find(v => v.outlet_pa < c.minimum_pa);
        assert.equal(await attr('breach','seconds'),String(breach.t));
        assert.equal(await page.getByTestId('pipe-marker').count(),result.action_s===null?0:1);
        const points = await page.getByTestId('pipe-chart').locator('polyline').getAttribute('points');
        assert.equal(points.split(' ').length, result.samples.length + 1);
        assert.doesNotMatch(points,/NaN|Infinity/);
        assert.equal(await attr('action','seconds'),result.action_s===null?null:String(result.action_s));
        assert.match(shown['pressure-verdict'],/Refus pour pression aval insuffisante/);
        const file = page.waitForEvent('download');
        await button(page, 'Exporter le dossier conduite').click();
        const downloaded = JSON.parse(await fs.readFile(await (await file).path(), 'utf8'));
        assert.equal(downloaded.schema_version, 'gazflow-characteristic-pipe/v1');
        assert.ok(Math.abs(downloaded.minimum_outlet_pa_abs-c.minimum_pa)<1e-6);
        assert.deepEqual(downloaded.request, request);
        assert.deepEqual(downloaded.result, result);
        await save(name+'.json',{...downloaded,shown});
        if (name==='64-close') {
          for (const width of [1440,390,320]) {
            await page.setViewportSize({width,height:960});
            await page.getByTestId('pipe-action').scrollIntoViewIfNeeded();
            await page.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth);
            await page.screenshot({path:path.join(out,'result-'+width+'.png')});
          }
          await page.setViewportSize({width:1440,height:980});
        }
      }
    }
    await field(page, 'cells', 0);
    await page.getByTestId('pipe-action').waitFor({state:'hidden'});
    assert.deepEqual(errors,[]);
    await save('session.json',{browser:browser.version(), contract:hash(raw),errors});
  } catch (e) {
    console.error((await page.locator('body').innerText()).slice(0,2000));
    throw e;
  } finally {
    await browser.close();
  }
}
main().catch(e=>{console.error(e);process.exitCode=1;});
