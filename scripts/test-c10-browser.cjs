#!/usr/bin/env node
/*
 * Recette C10 sur un front et une API v2 jetables avec file B11 et Chromium.
 * GAZFLOW_FRONT_URL, GAZFLOW_API_URL et PLAYWRIGHT_MODULE sont facultatifs.
 */
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const timeout = Number(process.env.GAZFLOW_C10_TIMEOUT_MS || 120000);

const fixture = `<network xmlns="http://gaslib.zib.de/Gas">
<nodes>
<source id="amont-c10"><height value="0"/><gasTemperature value="288.15"/><normDensity value="0.7162"/></source>
<sink id="aval-c10"><height value="0"/></sink>
<innode id="branche-c10"><height value="0"/></innode>
</nodes>
<connections>
<pipe id="tube-c10" from="amont-c10" to="aval-c10">
  <length value="1000"/><diameter value="0.5"/><roughness value="0.00001"/>
</pipe>
<pipe id="tube-aux-c10" from="amont-c10" to="branche-c10">
  <length value="20"/><diameter value="0.05"/><roughness value="0.00001"/>
</pipe>
<valve id="vanne-c10" from="amont-c10" to="branche-c10"/>
</connections>
</network>`;

async function json(response, action) {
  assert.ok(response.ok(), `${action} : HTTP ${response.status()} · ${await response.text()}`);
  return response.json();
}
const button = (page, name) => page.getByRole('button', { name, exact: true });
const field = (page, label, value) => page.getByLabel(label, { exact: true }).fill(String(value));
async function choose(page, fieldLabel, option) {
  await page.locator('.q-select').filter({ has: page.getByText(fieldLabel, { exact: true }) }).click();
  await page.getByRole('option', { name: option, exact: true }).click();
}
async function load(page, label, name, data) {
  const attachment = page.locator('.q-file').filter({ has: page.getByText(label, { exact: true }) });
  await attachment.locator('input[type=file]').setInputFiles({
    name, mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(data)),
  });
}

function initialFile(document) {
  const pressure = 5e6;
  return {
    schema_version: 'gazflow-plan-initial/v1', network_sha256: document.network_sha256,
    time_utc: '2025-10-25T04:00:00Z', source: 'État synthétique uniforme sans débit, défini à toutes les interfaces',
    initial: {
      method: 'supplied',
      pressure_pa_abs: Object.fromEntries(document.network.nodes.map(node => [node.id, pressure])),
      pipe_profiles: Object.fromEntries(document.network.edges.filter(edge => edge.kind === 'pipe').map(edge => [
        edge.id, [
          { position_m: 0, pressure_pa_abs: pressure, mass_flow_kg_s: 0 },
          { position_m: edge.length_m, pressure_pa_abs: pressure, mass_flow_kg_s: 0 },
        ],
      ])),
      conditions: { pressure_pa_abs: { 'amont-c10': pressure }, mass_injection_kg_s: { 'aval-c10': 0 } },
    },
    model: {
      model_options: { eos: 'ideal_gas', friction: 'nikuradse' },
      solver_options: { step_control: { adaptive: false, max_seconds: 900 } },
      closure: {
        temperature_k: 288.15, mole_fractions: { CH4: 1 },
        eos: { model: 'ideal_gas', cp_j_kg_k: 2200, specific_gas_constant_j_kg_k: 518 },
      },
    },
  };
}

function nomination(id, from, until, values) {
  return {
    schema_version: 'gazflow-plan-nomination/v1',
    id, source: `Hypothèse de demande déclarée ${id}`, from_utc: from, until_utc: until,
    mass_profiles_kg_s: { 'aval-c10': values.map(([time_s, value]) => ({ time_s, value })) },
  };
}

async function detailed(page, id) {
  const steps = [];
  let after = 0;
  while (true) {
    const next = await json(await page.request.get(new URL(`jobs/${id}/blocks?after=${after}&limit=16`, api).href), 'Sorties durables');
    for (const piece of next.blocks) steps.push(...piece.block.outputs);
    if (next.next_after == null) return steps;
    assert.ok(next.next_after > after);
    after = next.next_after;
  }
}

async function main() {
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1440, height: 980 }, acceptDownloads: true, timezoneId: 'Europe/Paris' });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', failure => errors.push(failure.message));
  page.setDefaultTimeout(timeout);
  try {
    const { document } = await json(await page.request.post(new URL('networks/import', api).href, {
      multipart: { format: 'gaslib', atmosphere_pa_abs: '101325',
        net: { name: 'c10-fixture.net', mimeType: 'application/xml', buffer: Buffer.from(fixture) } },
    }), 'Import du réseau C10');

    await page.goto(new URL('/transport-plan', front).href);
    if (await page.getByLabel('Réseau du plan', { exact: true }).inputValue() !== document.network_id) {
      await choose(page, 'Réseau du plan', document.network_id);
    }
    await load(page, 'État complet daté', 'etat.json', initialFile(document));
    await load(page, 'Nomination J', 'J.json', nomination('J-v1', '2025-10-25T04:00:00Z', '2025-10-26T05:00:00Z', [[0, 0], [3600, -.5]]));
    await load(page, 'Nomination J+1', 'J1.json', nomination('J1-v1', '2025-10-26T05:00:00Z', '2025-10-27T05:00:00Z', [[0, -.5]]));
    await page.getByText('Journée gazière datée', { exact: true }).click();
    await field(page, 'Date de début', '2025-10-25');
    await field(page, 'Fuseau IANA', 'Europe/Paris');
    await page.getByText(/J · 25 h.*J\+1 · 24 h/).waitFor();
    await field(page, 'Instant de renomination', 90000);
    await button(page, 'Geler la référence et le passé').click();
    await page.getByRole('status').filter({ hasText: /Référence gelée/ }).waitFor();
    await field(page, 'Origine du changement 1', 'Révision centrale reçue à 06 h');
    await load(page, 'Renomination 1', 'J1-v2.json', nomination('J1-v2', '2025-10-26T05:00:00Z', '2025-10-27T05:00:00Z', [[0, -.7]]));
    await field(page, 'Origine du changement 2', 'Maintenance de la vanne auxiliaire');
    await button(page, 'Ajouter une indisponibilité · variante 2').click();
    await choose(page, 'Ouvrage indisponible · variante 2', 'vanne-c10');
    await field(page, 'Début d’indisponibilité · variante 2', 91000);
    await field(page, 'Fin d’indisponibilité · variante 2', 92000);
    await button(page, 'Rejouer les plans').click();
    const results = page.getByRole('region', { name: 'Comparaison des variantes du plan' });
    await results.locator('[data-stock]').last().waitFor({ timeout });
    await page.waitForFunction(() => document.querySelectorAll('[data-stock]').length === 3, undefined, { timeout });

    const [download] = await Promise.all([page.waitForEvent('download'), button(page, 'Exporter le dossier calculé').click()]);
    const dossier = JSON.parse(await fs.readFile(await download.path(), 'utf8'));
    assert.equal(dossier.schema_version, 'gazflow-transport-dossier/v1');
    assert.equal(dossier.plan.cut_s, 90000);
    assert.deepEqual(dossier.plan.nominations.map(entry => entry.id), ['J-v1', 'J1-v1']);
    assert.equal(dossier.plan.variants[0].nomination.id, 'J1-v2');
    assert.equal(dossier.plan.variants[1].source, 'Maintenance de la vanne auxiliaire');
    assert.equal(dossier.executions.length, 3);
    const [baseline, replaced, outage] = dossier.executions;
    assert.equal(baseline.request.duration_s, 176400);
    for (const entry of dossier.executions) {
      assert.equal(entry.outcome.status, 'converged');
      assert.ok(entry.outcome.finalStock > 0);
      assert.equal(entry.report.last_accepted_time_s, 176400);
      assert.equal(entry.report.model_stamp.network_sha256, document.network_sha256);
      assert.equal(entry.outcome.driveEnergyJ, 0);
    }
    assert.notEqual(baseline.outcome.finalStock, replaced.outcome.finalStock);
    assert.deepEqual(outage.request.events, [
      { time_s: 91000, element_id: 'vanne-c10', action: 'close' },
      { time_s: 92000, element_id: 'vanne-c10', action: 'open' },
    ]);
    assert.ok(replaced.request.calendar_origin.source.includes('J-v1, J1-v1, J1-v2'));
    assert.ok(replaced.report.calendar_origin.source.includes('Révision centrale'));
    const histories = await Promise.all(dossier.executions.map(entry => detailed(page, entry.id)));
    const past = histories[0].filter(step => step.time_s < 90000);
    assert.equal(past.length, 24);
    assert.deepEqual(histories[1].filter(step => step.time_s < 90000), past);
    assert.deepEqual(histories[2].filter(step => step.time_s < 90000), past);

    const impossible = await page.request.post(new URL('jobs', api).href, {
      data: { id: 'c10-revision-stale-proof', expected_network_sha256: 'f'.repeat(64), request: baseline.request },
    });
    assert.equal(impossible.status(), 409);
    assert.equal((await impossible.json()).field, 'expected_network_sha256');

    await page.reload();
    await load(page, 'Ouvrir un dossier de plan', 'dossier.json', dossier);
    await results.getByRole('rowheader', { name: /^Référence/ }).waitFor();
    const reread = dossier.executions.map(entry => page.waitForResponse(item =>
      new URL(item.url()).pathname === `/api/v2/jobs/${entry.id}` && item.request().method() === 'GET'));
    await button(page, 'Relire les calculs').click();
    for (const response of await Promise.all(reread)) {
      const job = await json(response, 'Relecture du calcul durable');
      assert.equal(job.status, 'completed');
      assert.equal(job.result.last_accepted_time_s, 176400);
    }
    await page.waitForFunction(() => document.querySelectorAll('[data-stock]').length === 3);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ ensemble: dossier.executions.map(item => ({
      label: item.label, stock_kg: item.outcome.finalStock, énergie_J: item.outcome.driveEnergyJ,
    })), horizon_s: baseline.request.duration_s, sorties_avant_coupure_identiques: past.length,
    références: dossier.plan.nominations.map(file => file.id), rejet_révision_périmée: true }, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(-4300));
    process.exitCode = 1;
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
