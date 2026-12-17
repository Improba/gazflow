#!/usr/bin/env node
/*
 * Recette Playwright A09, avec un front GazFlow et une API sur une base jetable.
 * Prérequis : Node.js >= 20, Playwright et Chromium installés séparément du front.
 * Exemple depuis la racine du dépôt :
 *   NODE_PATH=/chemin/vers/node_modules \
 *   GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
 *   GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
 *   node scripts/test-a09-browser.cjs
 *
 * PLAYWRIGHT_MODULE peut pointer vers une installation de Playwright. GAZFLOW_A09_CORPUS
 * permet d'indiquer le dossier de fixtures si le script est lancé hors du dépôt.
 * GAZFLOW_A09_TIMEOUT_MS (120000 par défaut) fixe le délai maximal par opération.
 * GAZFLOW_A09_SCREENSHOT permet de conserver la vue des deux calculs.
 * Le front doit transmettre HTTP et WebSocket /api/v2 à la même API que celle indiquée.
 * La recette importe la conduite A02 et persiste des calculs et leurs dossiers.
 *
 * Les calculs utilisent l'API et le flux réels. Le troisième calcul échoue
 * sur un jalon placé 1 ms avant la fin, sous le pas minimal du moteur.
 * Les témoins historiques sont une copie JSON sans bilan et un HEAD à 404
 * simulant l'absence de dossier pour une exécution conservée sur le serveur.
 */

const assert = require('node:assert/strict');
const { readFile } = require('node:fs/promises');
const { resolve } = require('node:path');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const corpus = process.env.GAZFLOW_A09_CORPUS || resolve(__dirname, '../docs/testing/corpus/synthetic/odre');
const timeout = Number(process.env.GAZFLOW_A09_TIMEOUT_MS || 120000);
const day = 86400;
const hours = Array.from({ length: 24 }, (_, i) => (i + 1) * 3600);

async function json(response, operation) {
  assert.ok(response.ok(), `${operation} : HTTP ${response.status()} · ${await response.text()}`);
  return response.json();
}

async function fixture(request) {
  const net = await readFile(resolve(corpus, 'conduite.net'));
  const published = await readFile(resolve(corpus, 'profils.csv'), 'utf8');
  const manifest = JSON.parse(await readFile(resolve(corpus, 'manifest.json'), 'utf8'));
  const points = published.trim().split(/\r?\n/).slice(1).map(row => row.split(','))
    .filter(([tag]) => tag === 'rampe')
    .map(row => ({ time_s: Number(row[5]), value: -12 * Number(row[8]) }));
  assert.equal(points.length, 24);
  const receipt = await json(await request.post(new URL('networks/import', api).href, {
    multipart: {
      format: 'gaslib',
      atmosphere_pa_abs: '101325',
      net: { name: 'conduite.net', mimeType: 'application/xml', buffer: net },
    },
  }), 'Import de la conduite ODRÉ');
  return { networkId: receipt.document.network_id, points, peakTime: manifest.pic_historique.temps_s };
}

function choices(page, label) {
  return page.locator('.q-select').filter({ has: page.getByText(label, { exact: true }) });
}

async function select(page, label, value) {
  await choices(page, label).click();
  await page.getByRole('option', { name: value, exact: true }).click();
}

function demand(page, index) {
  return page.getByRole('spinbutton', { name: `Demande de la consigne ${index}`, exact: true });
}

function panel(page, title) {
  return page.locator('.summary-panel').filter({ has: page.getByRole('heading', { name: title, exact: true }) });
}

async function readRun(request, id) {
  const archive = await json(await request.get(new URL(`runs/${encodeURIComponent(id)}/export`, api).href, {
    headers: { Accept: 'application/json' },
  }), `Lecture de l'exécution ${id}`);
  assert.equal(archive.kind, 'transient');
  return archive;
}

async function launch(page, button, title) {
  const [response] = await Promise.all([
    page.waitForResponse(item => new URL(item.url()).pathname === '/api/v2/simulate/transient'
      && item.request().method() === 'POST'),
    page.getByRole('button', { name: button, exact: true }).click(),
  ]);
  const ticket = await json(response, 'Démarrage du calcul transitoire');
  assert.equal(ticket.status, 'accepted');
  const view = panel(page, title);
  await view.getByText(ticket.run_id, { exact: false }).waitFor();
  const archive = await readRun(page.request, ticket.run_id);
  return { archive, result: archive.result, sent: response.request().postDataJSON(), view };
}

function verifySetup(sent, networkId) {
  assert.equal(sent.network_id, networkId);
  assert.equal(sent.duration_s, day);
  assert.equal(sent.delivery, 'stream');
  assert.equal(sent.output_mode, 'requested');
  assert.deepEqual(sent.output_times_s, hours.slice(0, -1));
  assert.equal(sent.solver_options.step_control.adaptive, false);
  assert.equal(sent.solver_options.step_control.max_seconds, 60);
  assert.equal(sent.solver_options.integrator, 'implicit_euler');
  assert.equal(sent.model_options.eos, 'ideal_gas');
  assert.equal(sent.model_options.friction, 'nikuradse');
  assert.equal(sent.model_options.convective_term, false);
  assert.equal(sent.closure.max_cell_length_m, 1000);
  assert.equal(sent.closure.eos.specific_gas_constant_j_kg_k, 518);
  assert.equal(sent.closure.temperature_k, 288.15);
  assert.deepEqual(sent.initial.conditions.pressure_pa_abs, { amont: 5_000_000 });
}

function verifyComplete(result) {
  assert.equal(result.status, 'converged', result.reason);
  assert.equal(result.last_accepted_time_s, day);
  assert.deepEqual(result.accepted_steps.map(step => step.time_s), hours);
  assert.equal(result.summary.requested_end_s, day);
  assert.equal(result.summary.last_accepted_time_s, day);
  assert.equal(result.summary.accepted_steps, result.accepted_step_count);
  assert.ok(result.accepted_step_count > result.accepted_steps.length);
  assert.equal(result.summary.accepted.node_pressure_pa_abs.coverage.complete, result.accepted_step_count);
  return result.summary.accepted.node_pressure_pa_abs.max;
}

async function replay(page, expected) {
  const [download] = await Promise.all([
    page.waitForEvent('download'),
    page.getByRole('button', { name: 'Dossier d’étude ZIP', exact: true }).click(),
  ]);
  const zip = await readFile(await download.path());
  assert.equal(zip.subarray(0, 4).toString('hex'), '504b0304');
  await page.locator('.q-file').filter({ hasText: 'Fichier de résultats JSON ou dossier d’étude ZIP' }).locator('input[type=file]:enabled').setInputFiles({
    name: download.suggestedFilename(),
    mimeType: 'application/zip',
    buffer: zip,
  });
  const [response] = await Promise.all([
    page.waitForResponse(item => new URL(item.url()).pathname === '/api/v2/studies/replay'
      && item.request().method() === 'POST'),
    page.getByRole('button', { name: 'Rejouer le ZIP', exact: true }).click(),
  ]);
  const replayed = await json(response, 'Rejeu du dossier ZIP');
  assert.notEqual(replayed.run_id, expected.run_id);
  assert.deepEqual(replayed.model_stamp, expected.model_stamp);
  assert.deepEqual(replayed.summary, expected.summary);
  assert.deepEqual(replayed.accepted_steps, expected.accepted_steps);
  await panel(page, 'Variante').getByText(replayed.run_id, { exact: false }).waitFor();
  return replayed.run_id;
}

async function readHistorical(page, archive) {
  const historical = structuredClone(archive);
  historical.result.run_id += '-compatibilite-ancienne';
  delete historical.result.summary;
  delete historical.result.accepted_step_count;
  delete historical.result.last_accepted_time_s;
  await page.locator('.q-file').filter({ hasText: 'Fichier de résultats JSON ou dossier d’étude ZIP' }).locator('input[type=file]:enabled').setInputFiles({
    name: 'resultat-historique-v2.json', mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(historical)),
  });
  await page.getByRole('button', { name: 'Lire les résultats', exact: true }).click();
  const view = panel(page, 'Variante');
  await view.getByText(historical.result.run_id, { exact: false }).waitFor();
  await view.getByText('Bilan avant réduction indisponible pour cette exécution.', { exact: true }).waitFor();
  assert.equal(await view.getByText(/Dernier pas accepté à/).count(), 0);
}

async function compareRevisedNetwork(page, networkId, baseline) {
  const url = new URL(`networks/${encodeURIComponent(networkId)}`, api).href;
  const original = await json(await page.request.get(url), 'Lecture de la révision de référence');
  const network = structuredClone(original.network);
  const outlet = network.nodes.find(node => node.id === 'aval');
  assert.ok(outlet);
  outlet.pressure_bounds_pa_abs = { ...outlet.pressure_bounds_pa_abs, min: 4_000_000 };
  const revision = await json(await page.request.put(url, {
    data: { base_sha256: original.network_sha256, network },
  }), 'Nouvelle révision sous le même identifiant');
  assert.equal(revision.network_id, networkId);
  assert.notEqual(revision.network_sha256, baseline.model_stamp.network_sha256);

  await page.getByRole('button', { name: 'Dupliquer la journée', exact: true }).click();
  await page.getByText('La révision du réseau a changé.', { exact: true }).waitFor();
  const variant = await launch(page, 'Calculer la variante', 'Variante');
  assert.equal(variant.result.model_stamp.network_sha256, revision.network_sha256);
  await page.getByText('Les révisions de réseau diffèrent. Comparaison point par point indisponible.', { exact: true }).waitFor();
  await page.getByText('Entrées comparées', { exact: true }).click();
  assert.equal(await page.getByText('Entrées identiques pour les deux calculs.', { exact: true }).count(), 0);
  await variant.view.getByText('Marge minimale aux bornes de pression du réseau sur les sorties publiées', { exact: false }).waitFor();
  await variant.view.getByText('Marge propre à la nomination indisponible dans cette vue.', { exact: true }).waitFor();
}

async function savedRunWithoutStudy(page, runId) {
  const path = `/api/v2/runs/${encodeURIComponent(runId)}/study`;
  const methods = [];
  await page.route(url => url.pathname === path, async route => {
    const method = route.request().method();
    methods.push(method);
    if (method === 'HEAD') await route.fulfill({ status: 404 });
    else await route.continue();
  });
  const url = new URL('/transient', front);
  url.searchParams.set('run', runId);
  await page.goto(url.href);
  await panel(page, 'Résultat du calcul').getByText(runId, { exact: false }).waitFor();
  await page.getByText('Dossier d’étude indisponible pour cette exécution.', { exact: true }).waitFor();
  assert.deepEqual(methods, ['HEAD']);
  assert.equal(await page.getByRole('button', { name: 'Dossier d’étude ZIP', exact: true }).count(), 0);
  await page.getByRole('button', { name: 'Résultat JSON', exact: true }).waitFor();
}

async function main() {
  assert.ok(Number.isFinite(timeout) && timeout > 0, 'Délai GAZFLOW_A09_TIMEOUT_MS invalide');
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch({ headless: true });
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, acceptDownloads: true });
  page.setDefaultTimeout(timeout);
  page.setDefaultNavigationTimeout(timeout);
  const pageErrors = [];
  page.on('pageerror', failure => pageErrors.push(failure.message));
  try {
    const { networkId, points, peakTime } = await fixture(page.request);
    const [catalog] = await Promise.all([
      page.waitForResponse(item => new URL(item.url()).pathname === '/api/v2/networks'
        && item.request().method() === 'GET'),
      page.goto(new URL('/transient', front).href),
    ]);
    const available = await json(catalog, 'Catalogue du front');
    assert.ok(available.networks.some(item => item.id === networkId),
      'Le front doit utiliser la même API jetable que celle qui a importé la conduite');
    await select(page, 'Réseau', networkId);
    await page.getByRole('button', { name: 'Charger la journée ODRÉ', exact: true }).click();
    assert.equal(await demand(page, 24).inputValue(), String(-points[23].value));

    const baseline = await launch(page, 'Calculer la journée', 'Résultat du calcul');
    verifySetup(baseline.sent, networkId);
    assert.deepEqual(baseline.sent.boundary_profiles.mass_injection_kg_s.aval, {
      interpolation: 'step', points,
    });
    const maximum = verifyComplete(baseline.result);
    assert.equal(maximum.time_s, peakTime);
    assert.deepEqual(maximum.location, { node: 'aval' });
    const maxHourly = Math.max(...baseline.result.accepted_steps.map(step => step.pressure_pa_abs.aval));
    assert.ok(maximum.value > maxHourly, 'Le maximum doit échapper à la réduction horaire');
    const peakCell = baseline.view.getByRole('row').filter({
      has: page.getByRole('rowheader', { name: /Pression nodale/ }),
    }).getByRole('cell').last();
    await peakCell.getByText('Nœud aval', { exact: true }).waitFor();
    await peakCell.getByText(/2 h 01 min.*hors sorties publiées/).waitFor();

    await page.getByRole('button', { name: 'Retenir comme référence', exact: true }).click();
    await page.getByRole('button', { name: 'Dupliquer la journée', exact: true }).click();
    await select(page, 'Transitions', 'Paliers lissés sur 10 min');
    const smooth = await launch(page, 'Calculer la variante', 'Variante');
    verifySetup(smooth.sent, networkId);
    const smoothed = smooth.sent.boundary_profiles.mass_injection_kg_s.aval;
    assert.equal(smoothed.interpolation, 'linear');
    assert.deepEqual(smoothed.points.slice(0, 3), [
      points[0], { time_s: 3300, value: points[0].value }, { time_s: 3900, value: points[1].value },
    ]);
    const smoothMax = verifyComplete(smooth.result);
    assert.ok(smoothMax.value < maximum.value, 'Le cas lissé du banc doit réduire le pic');
    await page.getByRole('img', { name: 'Pressions publiées des deux variantes sur le même axe de temps' }).waitFor();
    await page.getByText(/24 instants comparables/).waitFor();
    await page.getByText('Écart des extrema nodaux avant réduction', { exact: true }).waitFor();
    if (process.env.GAZFLOW_A09_SCREENSHOT) {
      await page.screenshot({ path: process.env.GAZFLOW_A09_SCREENSHOT, fullPage: true });
    }
    const replayId = await replay(page, smooth.result);
    await readHistorical(page, smooth.archive);

    await page.getByRole('button', { name: 'Dupliquer la journée', exact: true }).click();
    await page.getByRole('button', { name: 'Ajouter une consigne', exact: true }).click();
    const cutoff = day - 0.001;
    await page.getByRole('spinbutton', { name: 'Temps écoulé de la consigne 25', exact: true }).fill(String(cutoff));
    await demand(page, 25).fill(String(-points[23].value + 0.1));
    const partial = await launch(page, 'Calculer la variante', 'Variante');
    verifySetup(partial.sent, networkId);
    assert.equal(partial.sent.boundary_profiles.mass_injection_kg_s.aval.points.at(-1).time_s, cutoff);
    assert.equal(partial.result.status, 'ill_posed', partial.result.reason);
    assert.ok(Math.abs(partial.result.last_accepted_time_s - cutoff) < 1e-8);
    assert.equal(partial.result.summary.last_accepted_time_s, partial.result.last_accepted_time_s);
    assert.equal(partial.result.summary.requested_end_s, day);
    assert.deepEqual(partial.result.accepted_steps.map(step => step.time_s), hours.slice(0, -1));
    await partial.view.getByText('Interrompue · problème mal posé', { exact: true }).waitFor();
    await partial.view.getByText(/Dernier pas accepté à.*sur 24 h 00 min demandées/).waitFor();
    assert.equal(await page.getByText('Écart des extrema nodaux avant réduction', { exact: true }).count(), 0);
    await compareRevisedNetwork(page, networkId, baseline.result);
    await savedRunWithoutStudy(page, replayId);
    assert.deepEqual(pageErrors, [], 'Erreurs JavaScript sur le parcours');

    console.log(JSON.stringify({
      reference: baseline.result.run_id,
      variante_lissee: smooth.result.run_id,
      rejeu: replayId,
      interruption_reelle: partial.result.run_id,
      dernier_pas_accepte_s: partial.result.last_accepted_time_s,
      pic_avant_reduction: maximum,
      ecart_au_maximum_horaire_pa: maximum.value - maxHourly,
      archive_historique: 'compatibilité vérifiée sur une copie de résultat réel sans bilan',
      ancienne_execution_serveur: 'résultat accessible avec HEAD du dossier à 404',
      revision_reseau: 'modification sous le même identifiant détectée',
    }, null, 2));
  } catch (failure) {
    console.error('Échec de la recette A09', failure);
    if (pageErrors.length) console.error('Erreurs JavaScript', pageErrors);
    console.error((await page.locator('body').innerText()).slice(0, 1800));
    process.exitCode = 1;
  } finally {
    await browser.close();
  }
}

main().catch(failure => {
  console.error(failure);
  process.exitCode = 1;
});
