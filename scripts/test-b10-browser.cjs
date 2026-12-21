#!/usr/bin/env node
/*
 * Recette B10 sur un front et une API v2 jetables avec Playwright et Chromium.
 * GAZFLOW_FRONT_URL, GAZFLOW_API_URL et PLAYWRIGHT_MODULE sont facultatifs.
 */
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const timeout = Number(process.env.GAZFLOW_B10_TIMEOUT_MS || 120000);

const fixture = `<network xmlns="http://gaslib.zib.de/Gas">
<nodes>
<source id="amont-b10" geoWGS84Long="2.25" geoWGS84Lat="48.82"><height value="0"/><gasTemperature value="288.15"/><normDensity value="0.7162"/></source>
<sink id="aval-b10" geoWGS84Long="2.35" geoWGS84Lat="48.9"><height value="0"/></sink>
</nodes>
<connections>
<pipe id="tube-b10" from="amont-b10" to="aval-b10">
  <length value="1000"/><diameter value="0.5"/><roughness value="0.00001"/>
</pipe>
<valve id="vanne-b10" from="amont-b10" to="aval-b10"/>
</connections>
</network>`;

const solver = {
  model_options: { eos: 'ideal_gas', friction: 'nikuradse' },
  solver_options: { step_control: { adaptive: false, max_seconds: 25 } },
  closure: {
    temperature_k: 288.15,
    mole_fractions: { CH4: 1 },
    eos: { model: 'ideal_gas', cp_j_kg_k: 2200, specific_gas_constant_j_kg_k: 518 },
  },
};
const thresholdEvent = tolerance => ({
  id: 'pression-basse', quantity: { kind: 'node_pressure', node_id: 'amont-b10' },
  direction: 'below', threshold: 4.95e6, rearm_threshold: 4.99e6,
  time_tolerance_s: tolerance, delay_s: 50, action: { kind: 'close', element_id: 'vanne-b10' },
});

async function json(response, action) {
  assert.ok(response.ok(), `${action} : HTTP ${response.status()} · ${await response.text()}`);
  return response.json();
}
const button = (page, name) => page.getByRole('button', { name, exact: true });
const field = (page, label, value) => page.getByLabel(label, { exact: true }).fill(String(value));
const tab = (page, name) => page.getByRole('tab', { name, exact: true });
async function choose(page, fieldLabel, option, scope = page) {
  await scope.locator('.q-select').filter({ has: page.getByText(fieldLabel, { exact: true }) }).click();
  await page.getByRole('option', { name: option, exact: true }).click();
}
async function downloadText(page, name) {
  const [download] = await Promise.all([page.waitForEvent('download'), button(page, name).click()]);
  return fs.readFile(await download.path(), 'utf8');
}
async function importNetwork(page) {
  const { document } = await json(await page.request.post(new URL('networks/import', api).href, {
    multipart: { format: 'gaslib', atmosphere_pa_abs: '101325',
      net: { name: 'b10-fixture.net', mimeType: 'application/xml', buffer: Buffer.from(fixture) } },
  }), 'Import B10');
  const network = document.network;
  network.nodes.find(node => node.id === 'aval-b10').pressure_bounds_pa_abs = { min: 4.97e6 };
  const path = new URL(`networks/${encodeURIComponent(document.network_id)}`, api).href;
  return json(await page.request.put(path, { data: { base_sha256: document.network_sha256, network } }), 'Borne B10');
}
function draft(networkId, tolerance) {
  return {
    ...solver, network_id: networkId, delivery: 'batch', duration_s: 400,
    initial: { method: 'steady', conditions: { pressure_pa_abs: { 'amont-b10': 5e6 }, mass_injection_kg_s: { 'aval-b10': -5 } } },
    boundary_profiles: { pressure_pa_abs: { 'amont-b10': { interpolation: 'linear',
      points: [{ time_s: 0, value: 5e6 }, { time_s: 400, value: 4.9e6 }] } } },
    conditional_events: [thresholdEvent(tolerance)],
    output_mode: 'requested', output_times_s: [100],
  };
}

async function liveResult(page, networkId) {
  await page.goto(new URL('/transient', front).href);
  await page.getByText('Chronologie des manœuvres', { exact: true }).waitFor();
  if (await page.getByRole('combobox', { name: 'Réseau', exact: true }).inputValue() !== networkId) await choose(page, 'Réseau', networkId);
  await field(page, 'Pression initiale', 50);
  await field(page, 'Durée', 400);
  await field(page, 'Résultats à conserver', 1);
  await choose(page, 'Nœud de soutirage', 'aval-b10');
  await field(page, 'Demande de la consigne 1', 5);
  await button(page, 'Ajouter un profil').click();
  await choose(page, 'Nœud de frontière', 'amont-b10');
  await choose(page, 'Grandeur imposée', 'Pression absolue');
  await choose(page, 'Interpolation du profil', 'Rampes linéaires');
  await field(page, 'Valeur du point 1', 50);
  await button(page, 'Ajouter un point').click();
  await field(page, 'Instant du point 2', 400);
  await field(page, 'Valeur du point 2', 49);

  await button(page, 'Ajouter un déclenchement').click();
  await field(page, 'Nom du déclenchement 1', 'pression-basse');
  await choose(page, 'Objet surveillé', 'amont-b10');
  await field(page, 'Seuil 1', 49.5);
  await field(page, 'Réarmement 1', 49.9);
  await field(page, 'Tolérance de localisation', 0.01);
  await field(page, 'Délai avant action', 50);
  await choose(page, 'Ouvrage · déclenchement 1', 'vanne-b10');
  await page.getByText('Options avancées', { exact: true }).click();
  await field(page, 'Modèle et recettes d’injection (JSON)', JSON.stringify(solver));
  const [response] = await Promise.all([
    page.waitForResponse(item => new URL(item.url()).pathname === '/api/v2/simulate/transient'
      && item.request().method() === 'POST'),
    button(page, 'Calculer la journée').click(),
  ]);
  assert.equal(response.request().postDataJSON().delivery, 'stream');
  const ticket = await json(response, 'Démarrage du flux B10');
  await page.getByRole('status', { name: 'Surveillance conditionnelle' }).getByText(/intervalle.*non résolu/).waitFor();
  await page.getByRole('region', { name: 'Déclenchements observés' }).getByRole('rowheader', { name: /pression-basse/ }).waitFor();
  const live = await json(await page.request.get(new URL(`runs/${ticket.run_id}/export`, api).href), 'Archive du flux B10');
  assert.equal(live.result.status, 'converged');
  assert.equal(live.result.conditional_monitoring.status, 'unresolved');
  return live;
}

async function checkMachine(page) {
  const net = fixture.replace('tube-b10', 'tube-station-b10');
  const { document } = await json(await page.request.post(new URL('networks/import', api).href, {
    multipart: { format: 'gaslib', atmosphere_pa_abs: '101325',
      net: { name: 'b10-station.net', mimeType: 'application/xml', buffer: Buffer.from(net) } },
  }), 'Import du témoin de station');
  const id = document.network_id;
  const path = new URL(`networks/${encodeURIComponent(id)}`, api).href;
  const l = 0.02;
  const roughness_m = 3.7 * 0.5 * (10 ** (-0.5 / Math.sqrt(l)));
  await json(await page.request.put(path, { data: { base_sha256: document.network_sha256, network: {
    nodes: [
      { id: 'a', kind: 'entry', elevation_m: 0 },
      { id: 'b', kind: 'interior', elevation_m: 0 },
      { id: 'c', kind: 'exit', elevation_m: 0 },
    ],
    edges: [
      { kind: 'compressor_station', id: 'station', from: 'a', to: 'b',
        limits: { internal_bypass_required: false, outlet_max_pressure_pa_abs: 4.5e6 },
        equipment: { recycle_installed: false,
          compressors: [{ kind: 'piston', id: 'unit', drive_id: 'drive', speed_bounds_per_s: { min: 0.5, max: 8 },
            operating_volume_m3: 0.5, max_torque_nm: 1e7, max_compression_ratio: 2, adiabatic_efficiency: 0.8 }],
          drives: [{ kind: 'gas_driven_motor', id: 'drive', max_power_coefficients: [5e6, 0, 0],
            energy_rate_coefficients: [100, 2.5, 0], max_power_measurements: [], energy_consumption_measurements: [] }],
          configurations: [{ id: 'one', stages: [{ number: 1, parallel_units: [{ compressor_id: 'unit', nominal_speed_per_s: 4 }] }] }],
        },
      },
      { kind: 'pipe', id: 'bc', from: 'b', to: 'c', length_m: 10000, diameter_m: 0.5, roughness_m },
    ],
  } } }), 'Modèle synthétique de station B06');
  const result = await json(await page.request.post(new URL('simulate/transient', api).href, { data: {
    network_id: id, delivery: 'batch', duration_s: 120, boundary_profiles: {}, output_mode: 'requested',
    model_options: solver.model_options,
    solver_options: { step_control: { adaptive: false, max_seconds: 60 } },
    closure: {
      temperature_k: 300, max_cell_length_m: 250, mole_fractions: { CH4: 1 },
      eos: { model: 'ideal_gas', cp_j_kg_k: 1750, specific_gas_constant_j_kg_k: 500 },
    },
    initial: { method: 'steady', conditions: { pressure_pa_abs: { a: 3e6, c: 4e6 }, stations: {
      station: { command: 'in_service', configuration_id: 'one', fuel_lhv_j_kg: 50e6,
        setpoint: { quantity: 'inlet_mass_flow_kg_s', value: 40 } },
    } } },
  } }), 'Calcul avec machine détaillée');
  assert.equal(result.status, 'converged');
  assert.equal(result.summary.stations.station.outlet_kg_s.min.time_s, 60);
  assert.equal(result.accepted_steps.length, 1);
  const point = result.accepted_steps[0].compressor_stations.station.machines[0];
  assert.ok(point.inlet_volume_flow_m3_s > 0 && point.head_j_kg > 0);
  await page.goto(new URL(`/transient?run=${result.run_id}`, front).href);
  const summary = page.locator('.summary-panel').filter({ hasText: 'Stations sur les pas acceptés' }).first();
  await summary.getByText('station', { exact: true }).first().click();
  await summary.locator('.summary-table').filter({ hasText: 'Combustible' }).getByText(/hors sorties publiées/).first().waitFor();
  await page.getByRole('button', { name: 'Examiner station à 60 s' }).click();
  await page.getByText(/Détail indisponible à cet instant/).waitFor();
  await button(page, 'Revenir aux sorties publiées').click();
  await tab(page, 'Trajectoire machine').click();
  const machineChart = page.getByRole('group', { name: 'Trajectoire de la machine aux sorties publiées et limites déclarées' });
  await machineChart.getByRole('button', { name: /Trajectoire publiée/ }).waitFor();
  return { delivered_min_time_s: 60, published_time_s: result.accepted_steps[0].time_s, machine: point.machine_id };
}

async function main() {
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1440, height: 980 }, acceptDownloads: true });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', failure => errors.push(failure.message));
  page.setDefaultTimeout(timeout);
  try {
    const network = await importNetwork(page);
    const live = await liveResult(page, network.network_id);
    const baseline = await json(await page.request.post(new URL('simulate/transient', api).href,
      { data: draft(network.network_id, .01) }), 'Calcul batch non résolu');
    const sampled = await json(await page.request.post(new URL('simulate/transient', api).href,
      { data: draft(network.network_id, 10) }), 'Calcul batch échantillonné');
    assert.equal(baseline.status, 'converged');
    assert.equal(sampled.status, 'converged');
    assert.equal(baseline.conditional_monitoring.status, 'unresolved');
    assert.deepEqual(sampled.conditional_monitoring, { status: 'sampled', unresolved_intervals: [] });
    assert.equal(baseline.events[0].event_id, 'pression-basse');
    assert.ok(baseline.events[0].bracket_start_s <= 200 && baseline.events[0].trigger_time_s >= 200);
    assert.deepEqual(live.result.events, baseline.events);
    assert.deepEqual(live.result.conditional_monitoring, baseline.conditional_monitoring);

    await page.goto(new URL(`/transient?run=${baseline.run_id}`, front).href);
    const analysis = page.getByRole('region', { name: 'Analyse des résultats transitoires' });
    await page.getByRole('status', { name: 'Surveillance conditionnelle' }).getByText(/intervalle.*non résolu/).waitFor();
    await page.getByText('Portée limitée aux observations numériques sur les pas calculés et aux encadrements publiés.', { exact: true }).waitFor();
    await page.getByRole('region', { name: 'Liste des contraintes' }).getByText('Intervalle non résolu', { exact: true }).waitFor();
    await button(page, 'Voir l’action pression-basse').click();
    await page.getByText(/Détail indisponible à cet instant/).waitFor();

    const bound = page.getByRole('row').filter({ hasText: 'Pression sous la borne basse' });
    await bound.getByRole('button', { name: /Examiner aval-b10 à 400 s/ }).click();
    await tab(page, 'Table et groupes').click();
    const table = page.getByRole('region', { name: 'Table des valeurs publiées' });
    const final = baseline.accepted_steps.at(-1);
    const pressure = final.pressure_pa_abs['aval-b10'];
    assert.equal(final.time_s, 400);
    assert.ok(pressure < 4.97e6);
    await table.locator(`[data-value="${pressure}"]`).waitFor();
    const csv = await downloadText(page, 'Exporter la table CSV');
    assert.ok(csv.includes(`"${baseline.run_id}","${network.network_sha256}","400","node","aval-b10","${pressure}"`));

    await tab(page, 'Profil par chemin').click();
    await page.getByRole('region', { name: 'Ouvrages du chemin' }).getByText('tube-b10', { exact: true }).waitFor();
    await tab(page, 'Carte temporelle').click();
    await page.getByRole('group', { name: 'Carte temporelle du réseau' }).getByRole('button', { name: 'Ouvrage tube-b10', exact: true }).click();
    await analysis.getByText('Ouvrage · tube-b10', { exact: true }).waitFor();
    await tab(page, 'Courbes XY').click();
    await page.getByRole('group', { name: 'Courbe XY aux sorties publiées' }).waitFor();

    await button(page, 'Retenir comme référence').click();
    const otherExport = await json(await page.request.get(new URL(`runs/${sampled.run_id}/export`, api).href), 'Archive échantillonnée');
    await page.locator('.q-file').filter({ hasText: 'Fichier de résultats JSON ou dossier d’étude ZIP' }).locator('input[type=file]:enabled').setInputFiles({
      name: 'sampled.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(otherExport)),
    });
    await button(page, 'Lire les résultats').click();
    await page.getByRole('status', { name: 'Surveillance conditionnelle' }).getByText(/couverture échantillonnée/).waitFor();
    const report = JSON.parse(await downloadText(page, 'Exporter le rapport comparatif'));
    assert.equal(report.reference.run_id, baseline.run_id);
    assert.deepEqual(report.reference.summary, baseline.summary);
    assert.deepEqual(report.variant.summary, sampled.summary);
    assert.deepEqual(report.reference.conditional_monitoring, baseline.conditional_monitoring);
    assert.deepEqual(report.variant.conditional_monitoring, sampled.conditional_monitoring);
    const dip = draft(network.network_id, 10);
    delete dip.conditional_events;
    dip.output_times_s = [400];
    dip.boundary_profiles.pressure_pa_abs['amont-b10'].points = [
      { time_s: 0, value: 5e6 }, { time_s: 200, value: 4.9e6 }, { time_s: 400, value: 5e6 },
    ];
    const reduced = await json(await page.request.post(new URL('simulate/transient', api).href,
      { data: dip }), 'Retour dans les limites');
    assert.equal(reduced.status, 'converged');
    assert.equal(reduced.accepted_steps.length, 1);
    assert.ok(reduced.accepted_steps[0].pressure_pa_abs['aval-b10'] > 4.97e6);
    const limits = reduced.summary.node_pressure_limits;
    assert.ok(limits.violated_steps > 0 && limits.first_violation.time_s < limits.minimum.time_s);
    assert.equal(limits.minimum.node, 'aval-b10');
    await page.goto(new URL(`/transient?run=${reduced.run_id}`, front).href);
    const panel = page.getByTestId('accepted-limits');
    await panel.getByText(/Premier dépassement observé/).waitFor();
    assert.match(await panel.innerText(), /instant non publié/);
    assert.match(await panel.innerText(), /le stock est inférieur/);
    if (process.env.GAZFLOW_UX_CAPTURES) {
      await page.evaluate(() => document.fonts.ready);
      await panel.screenshot({ path: process.env.GAZFLOW_UX_CAPTURES + '/pression.png', animations: 'disabled' });
    }
    await page.getByRole('row').filter({ hasText: 'Marge nodale minimale' }).getByRole('button').click();
    await page.getByText(/Détail indisponible à cet instant/).waitFor();
    console.log('Creux observé', limits);
    const station = await checkMachine(page);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ monitoring: baseline.conditional_monitoring, observed: baseline.events, station,
      time_s: final.time_s, pressure_pa_abs: pressure, margin_pa: pressure - 4.97e6,
      csv_complete: true, report_matches_engine: true }, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(-4300));
    process.exitCode = 1;
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
