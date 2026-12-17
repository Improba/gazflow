#!/usr/bin/env node
// Disposable loopback server and throwaway tokens only, see access-and-restore-d06.md.
const assert = require('node:assert/strict');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const { readFile } = require('node:fs/promises');
const { resolve } = require('node:path');
const { execFileSync } = require('node:child_process');

const base = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const directory = process.env.D06_TEST_DIRECTORY;
assert.ok(base.origin.startsWith('http://127.0.0.1:') && directory, 'Banc jetable en boucle locale requis.');
const api = base.origin + '/api/v2';
const roles = ['reader', 'editor', 'validator'];
const key = role => resolve(directory, role + '.token');

async function run() {
  const tokens = Object.fromEntries(await Promise.all(roles.map(async role =>
    [role, (await readFile(key(role), 'ascii')).trim()])));
  const browser = await chromium.launch({ headless: true });
  const errors = [];
  try {
    const page = await browser.newPage();
    page.setDefaultTimeout(90000);
    page.on('pageerror', failure => errors.push(failure.name));
    page.on('websocket', () => errors.push('WebSocket protégé inattendu'));
    page.on('request', request => {
      if (Object.values(tokens).some(token => request.url().includes(token))) errors.push('jeton en URL');
      if (request.headers().authorization && !request.url().startsWith(api + '/')) errors.push('origine inattendue');
    });
    const button = name => page.getByRole('button', { name, exact: true });
    const authenticate = async role => {
      await page.getByLabel('Jeton personnel').fill(tokens[role]);
      await button('Ouvrir les études').click();
      await button('Se déconnecter').waitFor();
      const stored = await page.evaluate(() => JSON.stringify([localStorage, sessionStorage]));
      assert.ok(!Object.values(tokens).some(token => stored.includes(token)));
    };
    const logout = async () => {
      await button('Se déconnecter').click();
      await page.getByLabel('Jeton personnel').waitFor();
    };
    const anon = await page.request.get(api + '/networks');
    assert.equal(anon.status(), 401);
    const net = await readFile(resolve(__dirname, '../docs/testing/corpus/synthetic/odre/conduite.net'));
    const imported = await page.request.post(api + '/networks/import', {
      multipart: { format: 'gaslib', atmosphere_pa_abs: '101325',
        net: { name: 'conduite.net', mimeType: 'application/xml', buffer: net } },
      headers: { Authorization: 'Bearer ' + tokens.editor }, maxRedirects: 0,
    });
    assert.ok(imported.ok());
    await page.goto(base.origin + '/transient');
    await page.getByLabel('Jeton personnel').fill('x'.repeat(43));
    await button('Ouvrir les études').click();
    await page.getByRole('alert').filter({ hasText: /Accès refusé/ }).waitFor();
    await authenticate('editor');
    await button('Charger la journée ODRÉ').click();
    const [response] = await Promise.all([
      page.waitForResponse(item => item.url() === api + '/simulate/transient'),
      button('Calculer la journée').click(),
    ]);
    assert.ok(response.ok());
    const request = response.request().postDataJSON();
    assert.equal(request.delivery, 'batch');
    const result = await response.json();
    assert.equal(result.status, 'converged');
    assert.equal(result.last_accepted_time_s, 86400);
    await page.getByText('Résultat du calcul', { exact: true }).waitFor();
    await logout();
    await page.goto(base.origin + '/exports?run=' + encodeURIComponent(result.run_id));
    await authenticate('reader');
    await page.getByText('En attente de validation.').waitFor();
    assert.equal(await button('Approuver cette version').count(), 0);
    const client = (role, ...args) => execFileSync('python3', [
      '-B', resolve(__dirname, 'gazflow-campaign.py'), '--api', api, '--token-file', key(role), ...args,
    ], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], timeout: 90000 });
    const file = resolve(directory, 'demande.json');
    await require('node:fs/promises').writeFile(file, JSON.stringify(request), { flag: 'wx' });
    assert.throws(() => client('reader', 'submit', 'test-d06', file),
      err => err.status === 1 && err.stderr.includes('HTTP 403'));
    assert.equal(JSON.parse(client('editor', 'submit', 'test-d06', file)).id, 'test-d06');
    const collected = client('reader', 'collect', 'test-d06').trim().split('\n');
    const terminal = JSON.parse(collected.at(-1)).job.result;
    assert.equal(terminal.last_accepted_time_s, 86400);
    assert.deepEqual(terminal.summary, result.summary);
    await logout();
    await authenticate('validator');
    const approve = button('Approuver cette version');
    await approve.waitFor();
    assert.ok(await approve.isDisabled());
    await page.getByRole('checkbox', { name: /J’ai examiné/ }).click();
    await approve.click();
    await page.getByText(/Version approuvée par/).waitFor();
    await logout();
    await authenticate('reader');
    await page.getByText(/Version approuvée par/).waitFor();

    await page.getByRole('link', { name: 'Carte et révisions', exact: true }).click();
    await page.getByRole('tab', { name: 'Révisions', exact: true }).click();
    await page.getByRole('heading', { name: 'Diagnostic du brouillon', exact: true }).waitFor();
    assert.ok(await button('Enregistrer la révision').isDisabled());
    assert.ok(await button('Exporter les tables CSV').isEnabled());
    await page.getByRole('link', { name: 'Importer un réseau', exact: true }).click();
    await page.getByRole('heading', { name: 'Importer un réseau', exact: true }).waitFor();
    await page.locator('.q-file').filter({ hasText: 'Topologie .net' }).locator('input[type=file]').setInputFiles({
      name: 'conduite.net', mimeType: 'application/xml', buffer: net,
    });
    assert.ok(await button('Importer').isDisabled());
    await page.getByRole('link', { name: 'Calculs par lot', exact: true }).click();
    await page.getByRole('heading', { name: 'Calculs par lot', exact: true }).waitFor();
    const calculate = button('Calculer');
    const requestList = page.getByLabel('Liste des études kind / request (JSON)');
    await requestList.fill(JSON.stringify([{ kind: 'nova', request: {} }]));
    assert.ok(await calculate.isDisabled());
    assert.ok(await button('Enregistrer la configuration JSON').isEnabled());

    await logout();
    await page.goto(base.origin + '/transient');
    await page.getByLabel('Jeton personnel').waitFor();
    assert.equal(await button('Calculer la journée').count(), 0);
    await authenticate('validator');
    await page.getByText(/Le calcul et le rejeu ZIP sont réservés/).waitFor();
    const archiveSelector = page.locator('.q-file').filter({ hasText: 'Fichier de résultats JSON ou dossier d’étude ZIP' });
    await archiveSelector.locator('input[type=file]').setInputFiles({
      name: 'etude.zip', mimeType: 'application/zip', buffer: Buffer.from('archive de test'),
    });
    assert.ok(await button('Rejouer le ZIP').isDisabled());
    await archiveSelector.locator('input[type=file]').setInputFiles({
      name: 'resultats.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify({
        schema_version: 'gazflow-export/v2', kind: 'transient', network_id: request.network_id, result,
      })),
    });
    assert.ok(await button('Lire les résultats').isEnabled());
    await button('Lire les résultats').click();
    await page.getByText('Résultat du calcul', { exact: true }).waitFor();
    await page.getByRole('link', { name: 'Calculs par lot', exact: true }).click();
    await page.getByText(/le lot doit contenir uniquement des validations de nomination/).waitFor();
    await requestList.fill(JSON.stringify([{ kind: 'nova', request: {} }]));
    assert.ok(await calculate.isEnabled());
    await requestList.fill(JSON.stringify([{ kind: 'nova', request: {} }, { kind: 'transient', request: {} }]));
    assert.ok(await calculate.isDisabled());

    await logout();
    await page.goto(base.origin);
    await authenticate('reader');
    await page.getByRole('heading', { name: 'Consulter une étude' }).waitFor();
    assert.equal(await button('Vérifier la nomination').count(), 0);
    await page.getByRole('link', { name: 'Reprendre une étude', exact: true }).click();
    await page.getByRole('heading', { name: 'Archives d’étude', exact: true }).waitFor();

    await page.goto('about:blank');
    await page.goBack();
    await page.getByLabel('Jeton personnel').waitFor();
    assert.equal(await requestList.count(), 0);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ authenticatedRoles: roles, acceptedSteps: result.accepted_step_count,
      approvalReadBack: true, campaignBlocks: collected.length - 1, preparationRoleControls: true,
      loginAfterReturning: true }));
  } finally {
    await browser.close();
  }
}

run().catch(error => {
  // Avoid printing browser traces or request objects containing test credentials.
  console.error(error.name, error.stack?.split('\n').filter(line => line.includes('test-d06-browser.cjs')).join('\n'));
  process.exitCode = 1;
});
