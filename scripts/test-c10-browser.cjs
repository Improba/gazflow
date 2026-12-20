#!/usr/bin/env node
/*
 * Recette C10 sur un front et une API v2 jetables avec file B11 et Chromium.
 * GAZFLOW_FRONT_URL, GAZFLOW_API_URL et PLAYWRIGHT_MODULE sont facultatifs.
 */
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const evidence = process.env.GAZFLOW_C10_EVIDENCE;
async function save(name, dossier, histories) {
  if (!evidence) return;
  const path = require('node:path');
  const bytes = JSON.stringify({ dossier, histories }) + '\n';
  await fs.writeFile(path.join(evidence, name), bytes, { flag: 'wx', mode: 0o600 });
  console.log('C10-EXPORT', name, require('node:crypto').createHash('sha256').update(bytes).digest('hex'));
}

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
const costFixture = `<network xmlns="http://gaslib.zib.de/Gas">
<nodes>
<source id="amont-c10"><height value="0"/><gasTemperature value="288.15"/><normDensity value="0.7162"/></source>
<sink id="aval-c10"><height value="0"/></sink>
</nodes>
<connections><pipe id="tube-c10" from="amont-c10" to="aval-c10">
  <length value="1000"/><diameter value="0.5"/><roughness value="0.00001"/>
</pipe></connections>
</network>`;
const startUtc = '2025-10-25T04:00:00Z';
const cutUtc = '2025-10-26T05:00:00Z';
const endUtc = '2025-10-27T05:00:00Z';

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

function nomination(id, from, until, values, node = 'aval-c10') {
  return {
    schema_version: 'gazflow-plan-nomination/v1',
    issued_at_utc: id === 'J1-v2' ? cutUtc : startUtc,
    id, source: `Hypothèse de demande déclarée ${id}`, from_utc: from, until_utc: until,
    mass_profiles_kg_s: { [node]: values.map(([time_s, value]) => ({ time_s, value })) },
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

function forecast(document) {
  return {
    schema_version: 'gazflow-plan-forecast/d03-v1', id: 'D03-test', source: 'Prévision de recette synthétique',
    network_sha256: document.network_sha256, issued_at_utc: startUtc,
    nodes: { 'aval-c10': { series: 'distribution-idf', method: 'calendar_residual', allocation_fraction: .25,
      pcs_0c_mj_per_kg: 50, slots: Array.from({ length: 49 }, (_, hour) => ({
        start_utc: new Date(Date.parse(startUtc) + hour * 3600000).toISOString().replace('.000Z', 'Z'),
        prediction_mwh_pcs_0c: hour === 0 ? 0 : hour < 25 ? 100 : 120, last_input_receipt_utc: startUtc,
      })) } },
  };
}

async function setCalendar(page) {
  await page.getByText('Journée gazière datée', { exact: true }).click();
  await field(page, 'Date de début', '2025-10-25');
  await field(page, 'Fuseau IANA', 'Europe/Paris');
  await page.getByText(/J · 25 h.*J\+1 · 24 h/).waitFor();
  await field(page, 'Instant de renomination', 90000);
}

async function importNetwork(page, name, contents) {
  const { document } = await json(await page.request.post(new URL('networks/import', api).href, {
    multipart: { format: 'gaslib', atmosphere_pa_abs: '101325',
      net: { name, mimeType: 'application/xml', buffer: Buffer.from(contents) } },
  }), 'Import du réseau C10');
  await page.goto(new URL('/transport-plan', front).href);
  if (await page.getByLabel('Réseau du plan', { exact: true }).inputValue() !== document.network_id) {
    await choose(page, 'Réseau du plan', document.network_id);
  }
  return document;
}

async function exportDossier(page) {
  const [download] = await Promise.all([page.waitForEvent('download'), button(page, 'Exporter le dossier calculé').click()]);
  return JSON.parse(await fs.readFile(await download.path(), 'utf8'));
}

async function verifyCost(page) {
  const document = await importNetwork(page, 'c10-cost-fixture.net', costFixture);
  const file = initialFile(document);
  file.model.model_options.quality = true;
  file.model.closure.quality = {
    injection_composition: { 'amont-c10': [1, ...Array(20).fill(0)] },
    combustion_temperature: 'c0', metering_temperature: 'c15',
    max_iterations: 80, damping: 0.85, mole_fraction_tolerance: 1e-10,
  };
  file.source = 'Conditions stationnaires déclarées pour la valorisation';
  file.initial = { method: 'steady', conditions: { pressure_pa_abs: { 'amont-c10': 3e6 }, mass_injection_kg_s: { 'aval-c10': -.5 } } };
  const costs = {
    schema_version: 'gazflow-plan-cost/v1', source: 'Prix et charges synthétiques de la référence',
    delivery_audit: { injection_nodes: ['amont-c10'], delivery_nodes: { 'aval-c10': {} } },
    transport_cost: {
      rule: 'source_mass_v1', opening_stock_eur_per_kg: .4, purchase_eur_per_kg: { 'amont-c10': .5 },
      loss_nodes: [], electricity_energy_j: 0, electricity_eur_per_mwh: 75, operating_cost_eur: 1.1,
    },
  };
  await load(page, 'État de départ daté', 'stationnaire.json', file);
  await load(page, 'Nomination J', 'J.json', nomination('J-C09', startUtc, cutUtc, [[0, -.5]]));
  await load(page, 'Nomination J+1', 'J1.json', nomination('J1-C09', cutUtc, endUtc, [[0, -.5]]));
  await load(page, 'Hypothèses de coût', 'couts.json', costs);
  await setCalendar(page);
  await button(page, 'Geler la référence et le passé').click();
  await field(page, 'Origine du changement 1', 'Hausse des charges déclarées');
  await field(page, 'Origine du changement 2', 'Charges en attente');
  await load(page, 'Charges de transport · variante 1', 'charges.json', {
    schema_version: 'gazflow-plan-charges/v1', source: 'Hypothèse alternative de charges',
    electricity_energy_j: 0, operating_cost_eur: 4.1,
  });
  await button(page, 'Rejouer les plans').click();
  await page.waitForFunction(() => document.querySelectorAll('[data-cost-eur]').length === 2, undefined, { timeout });
  await page.getByText('Charges de variante absentes', { exact: true }).waitFor();
  await page.getByText('3 € par rapport à la référence', { exact: true }).waitFor();
  await page.waitForFunction(() => document.querySelectorAll('[data-stock]').length === 3);
  const dossier = await exportDossier(page);
  const [base, candidate, missing] = dossier.executions;
  assert.equal(base.request.initial.method, 'steady');
  assert.match(base.request.calendar_origin.source, / · SHA-256 [a-f0-9]{64}$/);
  assert.equal(candidate.request.transport_cost.operating_cost_eur, 4.1);
  assert.equal(missing.request.transport_cost, undefined);
  assert.equal(missing.report.transport_cost, undefined);
  const first = base.report.transport_cost.report;
  const second = candidate.report.transport_cost.report;
  assert.equal(first.duration_s, 176400);
  assert.ok(Math.abs(first.deliveries['aval-c10'].mass_kg - 88200) < 1e-5);
  assert.ok(Math.abs(first.signed_residual_eur) < 1e-6);
  assert.ok(Math.abs(second.total_allocated_eur - first.total_allocated_eur - 3) < 1e-6);
  await page.reload();
  const editedPlan = structuredClone(dossier);
  editedPlan.plan.nominations[0].mass_profiles_kg_s['aval-c10'].push({ time_s: 3600, value: -.51 });
  await load(page, 'Ouvrir un dossier de plan', 'passe-modifie.json', editedPlan);
  await page.getByRole('alert').filter({ hasText: 'La requête du calcul déclaré diffère du plan gelé.' }).waitFor();
  const editedReport = structuredClone(dossier);
  editedReport.executions[1].report.transport_cost.report.total_allocated_eur -= 50;
  delete editedReport.executions[1].report.transport_cost.report.closing_stock;
  editedReport.executions[1].diagnostics = [null];
  editedReport.executions[1].outcome.finalStock = 98765432;
  await load(page, 'Ouvrir un dossier de plan', 'montant-declare.json', editedReport);
  await page.getByText('Résultat déclaré dans le dossier').last().waitFor();
  assert.equal(await page.locator('td').filter({ hasText: /^\s*À relire/ }).count(), 3);
  assert.equal(await page.locator('[data-cost-eur]').count(), 0);
  assert.equal(await page.locator('[data-stock]').count(), 0);
  assert.equal(await page.getByText('3 € par rapport à la référence', { exact: true }).count(), 0);
  await button(page, 'Relire les calculs').click();
  await page.getByText('3 € par rapport à la référence', { exact: true }).waitFor();
  await page.waitForFunction(() => document.querySelectorAll('[data-plan-past="matching"]').length === 2);
  const amounts = await page.locator('[data-cost-eur]').evaluateAll(cells => cells.map(cell => Number(cell.dataset.costEur)));
  assert.deepEqual(amounts, [first.total_allocated_eur, second.total_allocated_eur]);
  if (evidence) {
    await save('charges.json', dossier, await Promise.all(dossier.executions.map(entry => detailed(page, entry.id))));
  }
  // A cut inside a 16-step block must use that block's intermediate digest.
  // Change only the test browser's response, leaving the server records intact.
  for (const mode of ['missing', 'changed']) {
    const pattern = '**/jobs/' + candidate.id + '/blocks*';
    let intercepted = 0;
    await page.route(pattern, async route => {
      const response = await route.fetch();
      const body = await response.json();
      for (const { block } of body.blocks) {
        const index = block.outputs.findIndex(step => step.time_s === 90000);
        if (index < 0 || block.times_s.at(-1) <= 90000) continue;
        assert.match(block.output_prefix_sha256[index], /^[a-f0-9]{64}$/);
        if (mode === 'missing') delete block.output_prefix_sha256;
        else block.output_prefix_sha256[index] = 'f'.repeat(64);
        intercepted++;
      }
      await route.fulfill({ response, json: body });
    });
    try {
      await button(page, 'Relire les calculs').click();
      const expected = mode === 'missing' ? 'unavailable' : 'different';
      await page.waitForFunction(status => document.querySelectorAll('[data-plan-past="matching"]').length === 1
        && document.querySelectorAll('[data-plan-past="' + status + '"]').length === 1, expected, { timeout });
      assert.equal(intercepted, 1);
      assert.equal(await page.getByText('3 € par rapport à la référence', { exact: true }).count(), 0);
      assert.equal(await page.locator('[data-cost-eur]').count(), 2);
    } finally {
      await page.unroute(pattern);
    }
  }
  await button(page, 'Relire les calculs').click();
  await page.getByText('3 € par rapport à la référence', { exact: true }).waitFor();
  console.log('C10-PAST', 'missing=unavailable changed=different restored=matching');
  const pattern = '**/jobs/' + candidate.id + '/blocks*';
  for (const [mode, reason] of [
    ['stock', 'Énergies PCS des stocks de clôture différentes'],
    ['missing', 'Énergie PCS du stock indisponible'],
    ['delivery', 'Service différent pour aval-c10 à 93600 s'],
  ]) {
    await page.route(pattern, async route => {
      const response = await route.fetch();
      const body = await response.json();
      const target = mode === 'delivery' ? 93600 : first.duration_s;
      for (const { block } of body.blocks) {
        const step = block.outputs.find(output => output.time_s === target);
        if (!step) continue;
        const audit = step.quality.delivery_audit_cumulative;
        if (mode === 'stock') audit.gross_energy_balance.final_j *= .99;
        if (mode === 'missing') delete audit.gross_energy_balance;
        if (mode === 'delivery') audit.deliveries['aval-c10'].gross_energy_j *= .999;
      }
      await route.fulfill({ response, json: body });
    });
    try {
      await button(page, 'Relire les calculs').click();
      await page.getByText(reason, { exact: true }).waitFor({ timeout });
      assert.equal(await page.getByText('3 € par rapport à la référence', { exact: true }).count(), 0);
      assert.equal(await page.locator('[data-cost-eur]').count(), 2);
      console.log('C10-COST', mode, reason);
    } finally {
      await page.unroute(pattern);
    }
  }
  await button(page, 'Relire les calculs').click();
  await page.getByText('3 € par rapport à la référence', { exact: true }).waitFor();
  const staleNotice = page.getByRole('status').filter({ hasText: 'La comparaison porte sur le dernier dossier calculé.' });
  assert.equal(await staleNotice.count(), 0);
  await field(page, 'Nom de la variante 1', 'Variante modifiée');
  await staleNotice.waitFor();
  const prior = await exportDossier(page);
  assert.deepEqual(prior.plan, dossier.plan);
  await field(page, 'Nom de la variante 1', dossier.plan.variants[0].label);
  await staleNotice.waitFor({ state: 'hidden' });
  console.log('C10-UI', 'version calculée exportée, avertissement après modification, retiré après restauration');
  return { durée_s: first.duration_s, livré_kg: first.deliveries['aval-c10'].mass_kg,
    référence_eur: first.total_allocated_eur, variante_eur: second.total_allocated_eur };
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
    const document = await importNetwork(page, 'c10-fixture.net', fixture);
    const state = initialFile(document);
    state.initial.conditions.mass_injection_kg_s['branche-c10'] = 0;
    await load(page, 'État de départ daté', 'etat.json', state);
    await load(page, 'Nomination J', 'J.json', nomination('J-v1', startUtc, cutUtc, [[0, 0]], 'branche-c10'));
    const invalid = forecast(document);
    invalid.nodes['aval-c10'].slots[0].last_input_receipt_utc = cutUtc;
    await load(page, 'Prévision de soutirage datée', 'd03-future.json', invalid);
    await page.getByRole('alert').filter({ hasText: /instant d’émission/ }).waitFor();
    await load(page, 'Prévision de soutirage datée', 'd03.json', forecast(document));
    await page.getByText(/Prévision D03-test · émise le/).waitFor();
    // L’autre jour nomine le point hydraulique auxiliaire et prend la priorité sur D03 au point de sortie.
    const j1 = nomination('J1-v1', cutUtc, endUtc, [[0, -.5]]);
    j1.mass_profiles_kg_s['branche-c10'] = [{ time_s: 0, value: 0 }];
    await load(page, 'Nomination J+1', 'J1.json', j1);
    await setCalendar(page);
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

    const dossier = await exportDossier(page);
    assert.equal(dossier.schema_version, 'gazflow-transport-dossier/v1');
    assert.equal(dossier.plan.cut_s, 90000);
    assert.deepEqual(dossier.plan.nominations.map(entry => entry.id), ['J-v1', 'J1-v1']);
    assert.equal(dossier.plan.variants[0].nomination.id, 'J1-v2');
    assert.equal(dossier.plan.variants[1].source, 'Maintenance de la vanne auxiliaire');
    assert.equal(dossier.executions.length, 3);
    const [baseline, replaced, outage] = dossier.executions;
    assert.equal(baseline.request.duration_s, 176400);
    assert.equal(dossier.plan.forecast.id, 'D03-test');
    assert.ok(baseline.request.calendar_origin.source.includes('D03 D03-test'));
    assert.deepEqual(baseline.request.boundary_profiles.mass_injection_kg_s['aval-c10'].points[1], { time_s: 3600, value: -.5 });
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
    const atCut = histories[0].find(step => step.time_s === 90000);
    assert.ok(atCut, 'État à la coupure indisponible');
    assert.deepEqual(histories[1].find(step => step.time_s === 90000), atCut);
    assert.deepEqual(histories[2].find(step => step.time_s === 90000), atCut);
    await page.waitForFunction(() => document.querySelectorAll('[data-plan-past="matching"]').length === 2);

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
    await save('plan.json', dossier, histories);
    const cout = await verifyCost(page);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ ensemble: dossier.executions.map(item => ({
      label: item.label, stock_kg: item.outcome.finalStock, énergie_J: item.outcome.driveEnergyJ,
    })), horizon_s: baseline.request.duration_s, sorties_avant_coupure_identiques: past.length,
    références: dossier.plan.nominations.map(file => file.id), prévision: dossier.plan.forecast.id,
    rejet_prévision_future: true, rejet_révision_périmée: true, cout }, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(-4300));
    process.exitCode = 1;
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
