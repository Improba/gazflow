#!/usr/bin/env node
// Serveur jetable sans authentification, GasLib-11 et nlp-ipopt. Dossier neuf en argument.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const { join } = require('node:path');
const origin = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000').origin;
assert.ok(origin.startsWith('http://127.0.0.1:'), 'Test en boucle locale');
const folder = process.argv[2];
assert.ok(folder, 'Indiquer un dossier de mesures');
// Second pass after each saved input has been run through gazflow-back.
async function compare() {
  const read = async file => JSON.parse(await fs.readFile(join(folder, file), 'utf8'));
  for (const key of ['jour', 'pointe', 'steady', 'not_found', 'infeasible', 'transient', 'table']) {
    const input = await read(key + '.json');
    const web = await read(key + '.web.json');
    const cli = await read(key + '.cli.json');
    assert.equal(cli.schema_version, 'gazflow-calculation-result/v1');
    assert.equal(cli.network_sha256, input.network_sha256);
    assert.equal(cli.network_id, input.request.network_id);
    assert.equal(cli.kind, input.kind);
    // Only the two random identifiers are specific to each execution.
    assert.ok(web.run_id && cli.result.run_id);
    web.run_id = cli.result.run_id;
    if (cli.kind === 'nova' && web.outcome.verdict === 'feasible') {
      assert.equal(cli.replay.status, 'converged');
      assert.ok(web.outcome.replay_run_id && cli.replay.run_id);
      assert.equal(cli.result.outcome.replay_run_id, cli.replay.run_id);
      web.outcome.replay_run_id = cli.replay.run_id;
    } else {
      assert.equal(cli.replay, null);
    }
    assert.deepEqual(cli.result, web, key);
    console.log(key, 'résultats HTTP et CLI identiques hors identifiants');
  }
}
async function run() {
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch({ headless: true });
  const page = await browser.newPage({ viewport: { width: 1440, height: 960 }, locale: 'fr-FR', reducedMotion: 'reduce' });
  page.setDefaultTimeout(30000);
  const errors = [];
  page.on('pageerror', err => errors.push(err.message));
  const role = (type, name) => page.getByRole(type, { name, exact: true });
  const button = name => role('button', name);
  async function download(label, name) {
    const [file] = await Promise.all([page.waitForEvent('download'), button(label).click()]);
    await file.saveAs(join(folder, name));
    return fs.readFile(join(folder, name), 'utf8');
  }
  async function capture(name) {
    await page.mouse.move(1, 1);
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: join(folder, name + '.png'), animations: 'disabled' });
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1));
  }
  async function calculate(key, label, endpoint) {
    const file = JSON.parse(await download('Télécharger calcul.json', key + '.json'));
    const [response] = await Promise.all([
      page.waitForResponse(item => item.url().endsWith('/api/v2/' + endpoint), { timeout: 120000 }),
      button(label).click(),
    ]);
    assert.ok(response.ok(), 'Réponse HTTP ' + response.status());
    assert.equal(file.schema_version, 'gazflow-calculation/v1');
    assert.equal(file.request.network_id, 'GasLib-11');
    assert.deepEqual(file.request, response.request().postDataJSON());
    if (file.kind === 'nova') assert.match(file.request.nomination_sha256, /^[0-9a-f]{64}$/);
    // Keep the source intact. JSON.stringify would lose signed zeros in the flow report.
    const body = await response.body();
    const result = JSON.parse(body.toString('utf8'));
    assert.equal(file.network_sha256, result.model_stamp.network_sha256);
    await fs.writeFile(join(folder, key + '.web.json'), body);
    return result;
  }
  async function select(label, value) {
    await page.locator('.q-select').filter({ has: page.getByText(label, { exact: true }) }).click();
    await role('option', value).click();
  }
  try {
    if (process.argv[3] === '--reopen') {
      await page.goto(origin + '/transient');
      await page.locator('.q-file').filter({ hasText: 'Fichier de résultats JSON ou dossier d’étude ZIP' })
        .locator('input[type=file]:enabled').setInputFiles(join(folder, 'transient.cli.json'));
      const [response] = await Promise.all([
        page.waitForResponse(item => item.url().endsWith('/api/v2/exports/read')),
        button('Lire les résultats').click(),
      ]);
      assert.ok(response.ok(), await response.text());
      const saved = await response.json();
      const cli = JSON.parse(await fs.readFile(join(folder, 'transient.cli.json'), 'utf8'));
      assert.deepEqual(saved.result, cli.result);
      await page.getByTestId('accepted-limits').getByText(/Premier dépassement observé/).waitFor();
      assert.deepEqual(errors, []);
      console.log('Relecture CLI transitoire OK');
      return;
    }
    await page.goto(origin + '/?network=GasLib-11');
    await button('Charger le jour').click();
    await page.locator('summary').filter({ hasText: 'Calcul en ligne de commande' }).click();
    await capture('form');
    for (const key of ['jour', 'pointe']) {
      if (key === 'pointe') {
        await button('Charger la pointe').click();
        await page.getByText(/Les paramètres ont changé/).waitFor();
        await page.getByText(/Nomination du jour · G20/).waitFor();
      }
      const result = await calculate(key, 'Vérifier la nomination', 'nova/validate');
      assert.equal(result.outcome.verdict, 'feasible');
      const table = role('region', 'Pressions et débits par point');
      await table.waitFor();
      await page.getByText('Marge minimale aux sorties', { exact: true }).waitFor();
      const limiting = key === 'jour' ? 'exit03' : 'exit01';
      assert.equal(await table.locator('tbody tr:first-child th').innerText(), limiting);
      assert.equal(await table.locator('tbody tr').count(), Object.keys(result.outcome.boundaries).length);
      assert.match(await table.locator('tbody tr:first-child').innerText(), key === 'jour' ? /20,9301/ : /0,27679/);
      const csv = await download('Tous les points en CSV', key + '.csv');
      assert.equal(csv.trim().split('\r\n').length, 7);
      assert.ok(csv.includes(result.run_id) && csv.includes(limiting));
      await role('heading', 'Nomination vérifiée').evaluate(e => e.scrollIntoView({ block: 'start', behavior: 'instant' }));
      await capture(key);
      await page.locator('.verdict').screenshot({ path: join(folder, key + '-verdict.png'), animations: 'disabled' });
      if (key === 'pointe') {
        await page.setViewportSize({ width: 390, height: 844 });
        await button('Ouvrir la navigation').waitFor();
        await page.getByRole('navigation').waitFor({ state: 'hidden' });
        await table.evaluate(e => e.scrollIntoView({ block: 'center', behavior: 'instant' }));
        await capture('mobile');
        await page.setViewportSize({ width: 1440, height: 960 });
      }
    }
    await role('tab', 'Stationnaire').click();
    await select('Nœud de référence', 'entry01');
    await button('Ajouter un débit').click();
    await select('Point 1', 'exit01');
    await page.getByLabel('Débit 1', { exact: true }).fill('-2.5');
    await button('Télécharger calcul.json').click();
    await page.getByText(/Indiquez une commande pour la station/).waitFor();
    await button('Toutes en dérivation').click();
    await capture('steady');
    const result = await calculate('steady', 'Calculer le régime', 'simulate/steady');
    console.log('Stationnaire', result.status);
    assert.equal(result.status, 'converged');
    const input = JSON.parse(await fs.readFile(join(folder, 'steady.json')));
    assert.equal(input.request.conditions.mass_injection_kg_s.exit01, -2.5);
    await page.reload();
    await button('Charger la pointe').waitFor();
    await page.locator('summary').filter({ hasText: 'Calcul en ligne de commande' }).click();
    for (const [key, label] of [['not_found', 'Faisabilité indéterminée'], ['infeasible', 'Infaisabilité démontrée']]) {
      if (key === 'infeasible') {
        await button('Charger le jour').click();
        await page.getByLabel('Coefficient des soutirages', { exact: true }).fill('2');
      }
      const diagnostic = await calculate(key, 'Vérifier la nomination', 'nova/validate');
      assert.equal(diagnostic.outcome.verdict, key);
      await role('heading', label).waitFor();
      const card = page.locator('.verdict');
      assert.equal(await button('Tous les points en CSV').count(), 0);
      assert.equal(await page.getByText('Marge minimale aux sorties').count(), 0);
      const summary = await card.innerText();
      assert.match(summary, key === 'not_found' ? /dérivation forcée/ : /65,41667 kg\/s/);
      assert.doesNotMatch(summary, /local search|total maximum net injection|forced_bypass/);
      await card.screenshot({ path: join(folder, key + '.png'), animations: 'disabled' });
      await card.getByText(key === 'not_found' ? 'Journal technique de la recherche' : 'Justification du moteur').click();
      assert.match(await card.innerText(), key === 'not_found' ? /local search/ : /total maximum net injection/);
    }
    const example = require('../docs/testing/calcul-transient.json').request;
    await page.goto(origin + '/transient');
    await page.getByText('Chronologie des manœuvres', { exact: true }).waitFor();
    await select('Réseau', example.network_id);
    await select('Nœud à pression imposée', 'entry01');
    const fill = (name, value) => page.getByLabel(name, { exact: true }).fill(String(value));
    await fill('Pression initiale', 40.2);
    await fill('Durée', 60);
    await fill('Résultats à conserver', 1);
    await page.getByText('Options avancées', { exact: true }).click();
    await fill('Autres conditions initiales (JSON)', JSON.stringify(example.initial.conditions));
    await fill('Autres profils aux frontières (JSON)', JSON.stringify(example.boundary_profiles));
    const { solver_options, model_options, closure } = example;
    await fill('Modèle et recettes d’injection (JSON)', JSON.stringify({ solver_options, model_options, closure }));
    await page.getByText('Calcul en ligne de commande', { exact: true }).click();
    const file = JSON.parse(await download('Télécharger calcul.json', 'transient.json'));
    assert.equal(file.kind, 'transient');
    assert.equal(file.request.delivery, 'batch');
    const response = await page.request.post(origin + '/api/v2/simulate/transient', { data: file.request });
    assert.ok(response.ok(), await response.text());
    const body = await response.body();
    await fs.writeFile(join(folder, 'transient.web.json'), body);
    const transient = JSON.parse(body);
    assert.equal(transient.status, 'converged');
    assert.equal(transient.accepted_steps.length, 1);
    assert.ok(transient.summary.node_pressure_limits.violated_steps > 0);
    await fill('Modèle et recettes d’injection (JSON)', JSON.stringify({
      solver_options, model_options: { ...model_options, eos: 'gerg2008' },
      closure: { ...closure, eos: { model: 'gerg2008' }, max_cell_length_m: 2000 },
    }));
    await page.getByText('Paramètres physiques et numériques', { exact: true }).click();
    await page.getByText('Table GERG isotherme', { exact: true }).click();
    await button('Appliquer les paramètres').click();
    const tabulated = JSON.parse(await download('Télécharger calcul.json', 'table.json'));
    assert.equal(tabulated.request.gerg_isothermal_table, true);
    const tableResponse = await page.request.post(origin + '/api/v2/simulate/transient', { data: tabulated.request });
    assert.ok(tableResponse.ok(), await tableResponse.text());
    const tableBody = await tableResponse.body();
    const calculated = JSON.parse(tableBody);
    assert.equal(calculated.status, 'converged');
    assert.equal(calculated.model_stamp.eos_evaluation, 'pressure_table');
    await fs.writeFile(join(folder, 'table.web.json'), tableBody);
    assert.deepEqual(errors, []);
  } catch (error) {
    await page.screenshot({ path: join(folder, 'incident.png') });
    console.error((await page.locator('body').innerText()).slice(-900), errors);
    throw error;
  } finally { await browser.close(); }
}
(process.argv[3] === '--compare' ? compare() : run()).catch(error => { console.error(error); process.exitCode = 1; });
