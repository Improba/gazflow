#!/usr/bin/env node
/*
 * Recette B09 sur un front et une API v2 jetables avec Playwright et Chromium.
 * GAZFLOW_FRONT_URL, GAZFLOW_API_URL et PLAYWRIGHT_MODULE sont facultatifs.
 */
const assert = require('node:assert/strict');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const timeout = Number(process.env.GAZFLOW_B09_TIMEOUT_MS || 120000);

const fixture = `<network xmlns="http://gaslib.zib.de/Gas">
<nodes>
<source id="source-b09"><height value="0"/><gasTemperature value="288.15"/><normDensity value="0.7162"/></source>
<sink id="sink-b09"><height value="0"/></sink>
<innode id="branch-b09"><height value="0"/></innode>
</nodes>
<connections>
<pipe id="pipe-b09" from="source-b09" to="sink-b09">
  <length value="1000"/><diameter value="0.5"/><roughness value="0.00001"/>
</pipe>
<pipe id="branch-pipe-b09" from="source-b09" to="branch-b09">
  <length value="20"/><diameter value="0.05"/><roughness value="0.00001"/>
</pipe>
<valve id="gate-b09" from="source-b09" to="branch-b09"/>
</connections>
</network>`;

async function json(response, action) {
  assert.ok(response.ok(), `${action} : HTTP ${response.status()} · ${await response.text()}`);
  return response.json();
}
const button = (page, name) => page.getByRole('button', { name, exact: true });
const field = (page, label, value) => page.getByLabel(label, { exact: true }).fill(String(value));
async function choose(page, fieldLabel, option, scope = page) {
  await scope.locator('.q-select').filter({ has: page.getByText(fieldLabel, { exact: true }) }).click();
  await page.getByRole('option', { name: option, exact: true }).click();
}

async function main() {
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1360, height: 900 }, timezoneId: 'Europe/Paris' });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', failure => errors.push(failure.message));
  page.setDefaultTimeout(timeout);
  try {
    const { document } = await json(await page.request.post(new URL('networks/import', api).href, {
      multipart: {
        format: 'gaslib', atmosphere_pa_abs: '101325',
        net: { name: 'b09-fixture.net', mimeType: 'application/xml', buffer: Buffer.from(fixture) },
      },
    }), 'Import B09');
    await page.goto(new URL('/transient', front).href);
    if (await page.getByRole('combobox', { name: 'Réseau', exact: true }).inputValue() !== document.network_id) {
      await choose(page, 'Réseau', document.network_id);
    }
    await page.getByText('Chronologie des manœuvres', { exact: true }).waitFor();
    await page.getByText('Journée gazière datée', { exact: true }).click();
    await field(page, 'Date de début', '2025-03-29');
    await field(page, 'Fuseau IANA', 'Europe/Paris');
    await page.getByText(/Durée physique 23 h/).waitFor();
    await field(page, 'Résultats à conserver', 1);

    await button(page, 'Ajouter un profil').click();
    await choose(page, 'Nœud de frontière', 'sink-b09');
    await field(page, 'Valeur du point 1', -5);
    await page.getByText(/Masse nette prescrite -414[\s\u202f]000 kg/).waitFor();

    await button(page, 'Ajouter une manœuvre').click();
    await choose(page, 'Horloge · Instant de la manœuvre 1', 'Heure locale');
    await field(page, 'Instant de la manœuvre 1', '2025-03-30T02:30');
    await page.getByText(/Cette heure locale est absente/).waitFor();
    await choose(page, 'Ouvrage · manœuvre 1', 'gate-b09');
    await choose(page, 'Action · manœuvre 1', 'Ouvrir');

    await field(page, 'Date de début', '2025-10-25');
    await page.getByText(/Durée physique 25 h/).waitFor();
    await page.getByText(/Masse nette prescrite -450[\s\u202f]000 kg/).waitFor();
    await field(page, 'Instant de la manœuvre 1', '2025-10-26T02:30');
    await page.getByText(/Cette heure est répétée/).waitFor();
    await choose(page, 'Décalage UTC · Instant de la manœuvre 1', '+02:00');

    await button(page, 'Ajouter une manœuvre').click();
    await choose(page, 'Horloge · Instant de la manœuvre 2', 'Heure locale');
    await field(page, 'Instant de la manœuvre 2', '2025-10-26T02:30');
    await choose(page, 'Décalage UTC · Instant de la manœuvre 2', '+01:00');
    await choose(page, 'Ouvrage · manœuvre 2', 'gate-b09');

    await button(page, 'Ajouter un profil').click();
    const pressure = page.locator('article').filter({ has: page.getByText('Profil 2', { exact: true }) });
    await choose(page, 'Nœud de frontière', 'source-b09', pressure);
    await choose(page, 'Grandeur imposée', 'Pression absolue', pressure);
    await choose(page, 'Interpolation du profil', 'Rampes linéaires', pressure);
    await field(pressure, 'Valeur du point 1', 50);
    await button(pressure, 'Ajouter un point').click();
    await field(pressure, 'Instant du point 2', 400);
    await field(pressure, 'Valeur du point 2', 49);

    await button(page, 'Ajouter un déclenchement').click();
    await field(page, 'Nom du déclenchement 1', 'pression-basse');
    await choose(page, 'Objet surveillé', 'source-b09');
    await field(page, 'Seuil 1', 49.5);
    await field(page, 'Réarmement 1', 49.9);
    await field(page, 'Tolérance de localisation', 10);
    await field(page, 'Délai avant action', 50);
    await choose(page, 'Ouvrage · déclenchement 1', 'gate-b09');

    const [started] = await Promise.all([
      page.waitForResponse(item => new URL(item.url()).pathname === '/api/v2/simulate/transient'
        && item.request().method() === 'POST'),
      button(page, 'Calculer la journée').click(),
    ]);
    const payload = started.request().postDataJSON();
    assert.equal(payload.network_id, document.network_id);
    assert.equal(payload.duration_s, 90000);
    assert.equal(payload.calendar_origin.start_utc, '2025-10-25T04:00:00Z');
    assert.deepEqual(payload.events, [
      { time_s: 73800, element_id: 'gate-b09', action: 'open' },
      { time_s: 77400, element_id: 'gate-b09', action: 'close' },
    ]);
    assert.equal(payload.conditional_events[0].threshold, 4950000);
    assert.deepEqual(payload.boundary_profiles.mass_injection_kg_s['sink-b09'].points, [{ time_s: 0, value: -5 }]);

    const ticket = await json(started, 'Simulation B09');
    await button(page, 'Résultat JSON').waitFor();
    const result = await json(await page.request.get(new URL(`runs/${ticket.run_id}/export`, api).href), 'Résultat B09');
    assert.equal(result.result.status, 'converged', JSON.stringify(result.result));
    assert.equal(result.result.last_accepted_time_s, 90000);
    const fired = result.result.events[0];
    assert.equal(fired.event_id, 'pression-basse');
    assert.ok(fired.bracket_start_s <= 200 && fired.trigger_time_s >= 200, JSON.stringify(fired));
    assert.equal(fired.action_time_s, fired.trigger_time_s + 50);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ heures: [23, 25], masses_kg: [-414000, -450000],
      ordonnancement_s: payload.events.map(event => event.time_s), déclenchement: fired }, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(0, 3300));
    process.exitCode = 1;
  } finally {
    await browser.close();
  }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
