#!/usr/bin/env node
// Recette du formulaire avancé sur une conduite académique jetable.
const assert = require('node:assert/strict');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const token = process.env.GAZFLOW_STUDY_PARAMS_TOKEN;
const headers = token ? { Authorization: `Bearer ${token}` } : {};
const fixture = `<network xmlns="http://gaslib.zib.de/Gas">
<nodes>
<source id="amont-reglages"><height value="0"/><gasTemperature value="320"/><normDensity value="0.7162"/></source>
<sink id="aval-reglages"><height value="0"/></sink>
</nodes>
<connections><pipe id="tube-reglages" from="amont-reglages" to="aval-reglages">
<length value="1600"/><diameter value="0.8"/><roughness value="0.00001"/>
</pipe></connections></network>`;

const expert = {
  model_options: { reference_conditions: { temperature_k: 288.15, pressure_pa: 100000 } },
  solver_options: { step_control: { absolute_flow_kg_s: 2e-6 } },
  closure: {
    temperature_k: 288.15, mole_fractions: { CH4: .85, H2: .15 }, eos: { model: 'gerg2008' }, velocity_warning_m_s: 30,
  },
};

async function json(response, action) {
  assert.ok(response.ok(), `${action} · HTTP ${response.status()} · ${await response.text()}`);
  return response.json();
}
const button = (page, name) => page.getByRole('button', { name, exact: true });
const field = (page, label) => page.locator('form').filter({ hasText: 'Options avancées' })
  .getByLabel(label, { exact: true });
async function choose(page, fieldLabel, option) {
  await page.locator('.q-select').filter({ has: page.getByText(fieldLabel, { exact: true }) }).click();
  await page.getByRole('option', { name: option, exact: true }).click();
}

async function main() {
  assert.ok([front, api].every(url => ['http:', 'https:'].includes(url.protocol)
    && ['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)), 'Instance locale de recette requise.');
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    page.setDefaultTimeout(Number(process.env.GAZFLOW_STUDY_PARAMS_TIMEOUT_MS || 120000));
    const errors = [];
    page.on('pageerror', failure => errors.push(failure.message));
    const { document } = await json(await page.request.post(new URL('networks/import', api).href, { headers,
      multipart: { format: 'gaslib', atmosphere_pa_abs: '101325',
        net: { name: 'reglages.net', mimeType: 'application/xml', buffer: Buffer.from(fixture) } },
    }), 'Import de la conduite');
    assert.equal(document.network.edges.find(edge => edge.id === 'tube-reglages').length_m, 1600);

    await page.goto(new URL('/transient', front).href);
    if (token) {
      await page.getByLabel('Jeton personnel', { exact: true }).fill(token);
      await button(page, 'Ouvrir les études').click();
    }
    await page.getByRole('heading', { name: 'Étude transitoire', exact: true }).waitFor();
    if (await page.getByRole('combobox', { name: 'Réseau', exact: true }).inputValue() !== document.network_id) {
      await choose(page, 'Réseau', document.network_id);
    }
    await field(page, 'Pression initiale').fill('30');
    await field(page, 'Durée').fill('1');
    await field(page, 'Résultats à conserver').fill('');
    const calculate = button(page, 'Calculer la journée');
    await page.getByText('Options avancées', { exact: true }).click();
    await page.getByText('Paramètres physiques et numériques', { exact: true }).click();
    const model = field(page, 'Modèle et recettes d’injection (JSON)');
    assert.equal(await model.inputValue(), '');
    assert.equal(await field(page, 'Température du gaz').inputValue(), '288.15');
    await field(page, 'Température du gaz').fill('321');
    assert.ok(await calculate.isDisabled(), 'Les réglages en attente doivent suspendre le lancement.');
    await button(page, 'Annuler les réglages en attente').click();
    assert.equal(await model.inputValue(), '');
    assert.equal(await field(page, 'Température du gaz').inputValue(), '288.15');

    await model.fill(JSON.stringify(expert));
    await choose(page, 'Gaz du modèle', 'Méthane pur (G20)');
    await choose(page, 'Équation d’état', 'Gaz parfait');
    await choose(page, 'Frottement', 'Nikuradse');
    await choose(page, 'Intégrateur', 'TR-BDF2');
    await choose(page, 'Régime du pas', 'Pas imposé');
    await field(page, 'Température du gaz').fill('320');
    await field(page, 'Capacité thermique cp').fill('1750');
    await field(page, 'Constante spécifique R').fill('500');
    await field(page, 'Nombre de mailles').fill('64');
    await field(page, 'Pas minimal').fill('.25');
    await field(page, 'Pas maximal').fill('.125');
    await button(page, 'Appliquer les paramètres').click();
    await page.getByRole('alert').filter({ hasText: /pas minimal doit être inférieur/ }).waitFor();
    assert.ok(await calculate.isDisabled());
    assert.deepEqual(JSON.parse(await model.inputValue()), expert);
    await field(page, 'Pas minimal').fill('.0625');
    await button(page, 'Appliquer les paramètres').click();
    const edited = JSON.parse(await model.inputValue());
    assert.deepEqual(edited, {
      model_options: { ...expert.model_options, eos: 'ideal_gas', friction: 'nikuradse' },
      solver_options: { integrator: 'tr_bdf2', step_control: { ...expert.solver_options.step_control,
        adaptive: false, min_seconds: .0625, max_seconds: .125 } },
      closure: { ...expert.closure, temperature_k: 320, max_cell_length_m: 25, mole_fractions: { CH4: 1 },
        eos: { model: 'ideal_gas', cp_j_kg_k: 1750, specific_gas_constant_j_kg_k: 500 } },
    });
    const [response] = await Promise.all([
      page.waitForResponse(item => new URL(item.url()).pathname === '/api/v2/simulate/transient' && item.request().method() === 'POST'),
      calculate.click(),
    ]);
    const body = response.request().postDataJSON();
    for (const key of ['model_options', 'solver_options', 'closure']) assert.deepEqual(body[key], edited[key]);
    assert.deepEqual(body.initial.conditions.pressure_pa_abs, { 'amont-reglages': 3e6 });
    assert.equal(body.duration_s, 1);
    const result = await json(response, 'Calcul des réglages guidés');
    await page.getByRole('heading', { name: 'Résultat du calcul', exact: true }).waitFor();
    const saved = await json(await page.request.get(new URL(`runs/${encodeURIComponent(result.run_id)}/export`, api).href, { headers }), 'Résultat archivé');
    assert.equal(saved.result.status, 'converged');
    assert.equal(saved.result.mesh.max_cell_length_m, 25);
    assert.equal(saved.result.model_stamp.solver_options.integrator, 'tr_bdf2');
    assert.equal(saved.result.model_stamp.solver_options.step_control.max_seconds, .125);
    assert.equal(saved.result.model_stamp.model_options.friction, 'nikuradse');
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ run: result.run_id, mesh_m: 25, maximum_step_s: .125, expert_options_preserved: true }));
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
