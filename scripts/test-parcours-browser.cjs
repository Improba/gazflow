#!/usr/bin/env node
// Serveur v2 local jetable avec IPOPT et GasLib-11 et 40 installés.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const { join } = require('node:path');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const origin = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000').origin;
assert.ok(origin.startsWith('http://127.0.0.1:'), 'Banc éphémère en boucle locale requis.');
const captures = process.env.GAZFLOW_UX_CAPTURES;
async function run() {
  const browser = await chromium.launch({ headless: true });
  const errors = [];
  const page = await browser.newPage({ viewport: { width: 1440, height: 960 }, locale: 'fr-FR', reducedMotion: 'reduce' });
  page.on('pageerror', err => errors.push(err.message));
  page.setDefaultTimeout(20000);
  const role = (type, name) => page.getByRole(type, { name, exact: true });
  const button = name => role('button', name);
  const menu = name => page.getByRole('navigation').getByRole('link', { name, exact: true });
  const field = name => page.locator('.q-select').filter({ has: page.getByText(name, { exact: true }) });
  const simulate = role('link', 'Simuler une journée');
  async function select(label, value) {
    await field(label).click();
    const item = role('option', value);
    await item.click();
    await item.waitFor({ state: 'detached' });
  }
  async function capture(name) {
    await page.evaluate(() => document.fonts.ready);
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
    if (captures) await page.screenshot({ path: join(captures, name + '.png'), animations: 'disabled' });
    const extra = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    assert.ok(extra <= 1, name + ' déborde de ' + extra + ' px');
    console.log('écran', name);
  }
  async function home() {
    await role('heading', 'Vérifier une nomination').waitFor();
    await role('img', 'Schéma des connexions de GasLib-11').waitFor();
    await button('Charger le jour').click();
    await field('Composition du gaz').getByText('G20, méthane pur', { exact: true }).waitFor();
  }
  try {
    await page.goto(origin);
    await home();
    const simulationTarget = new URL(await simulate.getAttribute('href'), origin);
    assert.equal(simulationTarget.pathname, '/transient');
    assert.equal(simulationTarget.searchParams.get('network'), 'GasLib-11');
    assert.equal(await page.getByRole('navigation').locator('[aria-current=page]').count(), 1);
    await capture('accueil');
    const [response] = await Promise.all([
      page.waitForResponse(item => item.url().endsWith('/api/v2/nova/validate'), { timeout: 120000 }),
      button('Vérifier la nomination').click(),
    ]);
    assert.ok(response.ok(), 'validation HTTP ' + response.status());
    const body = response.request().postDataJSON();
    assert.equal(body.network_id, 'GasLib-11');
    assert.equal(body.preset, 'g20_nominal');
    assert.equal(body.nomination.nomination_id, 'nomination_jour');
    const result = await response.json();
    assert.equal(result.outcome.verdict, 'feasible');
    await role('heading', 'Nomination vérifiée').waitFor();
    await page.getByText('Marge minimale aux sorties', { exact: true }).waitFor();
    await simulate.waitFor();
    await capture('verdict');
    await button('Charger la pointe').click();
    await page.getByText(/Les paramètres ont changé/).waitFor();
    const archiveLink = role('link', 'Ouvrir dans les archives');
    const archiveTarget = new URL(await archiveLink.getAttribute('href'), origin);
    assert.equal(archiveTarget.searchParams.get('run'), result.run_id);
    await archiveLink.click();
    await page.getByText(/Nomination vérifiée par un rejeu hydraulique/).waitFor();
    const completeId = page.getByText(result.run_id, { exact: true });
    const disclosure = page.locator('summary').filter({ hasText: 'Identifiant complet' });
    assert.equal(await completeId.isVisible(), false);
    await disclosure.focus();
    await page.keyboard.press('Enter');
    await completeId.waitFor();
    await page.keyboard.press('Enter');
    await completeId.waitFor({ state: 'hidden' });

    const compactId = `${result.run_id.slice(0, 11)}…${result.run_id.slice(-6)}`;
    const search = page.getByLabel('Rechercher dans les études récentes', { exact: true });
    const recent = page.getByRole('group', { name: 'Études récentes' });
    if (process.env.GAZFLOW_PAIR40_REVIEW) {
      const path = process.env.GAZFLOW_PAIR40_REVIEW;
      const report = JSON.parse(await fs.readFile(path, 'utf8'));
      const localFile = page.locator('input[type="file"][accept*=".json"]');
      const comparison = role('heading', 'GasLib-40 · Comparaison de deux conduites');
      let uploads = 0;
      const countUpload = request => {
        if (request.method() === 'POST' && new URL(request.url()).pathname === '/api/v2/exports/read') uploads += 1;
      };
      page.on('request', countUpload);
      await localFile.setInputFiles(path);
      await comparison.waitFor();
      await page.waitForFunction(() => document.activeElement?.textContent?.trim() ===
        'GasLib-40 · Comparaison de deux conduites');
      await page.getByText(`Préférence déclarée pour la conduite ${report.préférence}`, { exact: true }).waitFor();
      assert.equal(await button('Enregistrer le fichier original').count(), 1);
      assert.equal(await button('Approuver cette version').count(), 0);
      await page.setViewportSize({ width: 390, height: 844 });
      await button('Ouvrir la navigation').waitFor();
      await menu('Capacité par sortie').waitFor({ state: 'hidden' });
      await page.waitForFunction(() => {
        const panel = document.querySelector('.q-page-container');
        return panel && parseFloat(getComputedStyle(panel).paddingLeft) === 0;
      });
      await comparison.evaluate(item => item.scrollIntoView({ block: 'center', behavior: 'instant' }));
      await capture('mobile-comparaison-gaslib40');
      await page.setViewportSize({ width: 1440, height: 960 });
      await menu('Capacité par sortie').waitFor();
      await localFile.setInputFiles({
        name: 'comparaison-incoherente.json',
        mimeType: 'application/json',
        buffer: Buffer.from(JSON.stringify({ ...report, points_service_verifies: -1 })),
      });
      await page.getByRole('alert').filter({ hasText: /Comparaison GasLib-40 incohérente/ }).waitFor();
      assert.equal(await comparison.count(), 0);
      assert.equal(uploads, 0);
      page.off('request', countUpload);
    }
    await search.fill('introuvable-parcours');
    await page.getByText(/Aucune étude récente ne correspond/).waitFor();
    await search.fill(result.run_id);
    await recent.getByText(compactId, { exact: true }).waitFor();
    await search.fill(compactId);
    const matchingArchive = recent.getByRole('button').filter({ hasText: compactId });
    await matchingArchive.click();
    await page.getByText(/Nomination vérifiée par un rejeu hydraulique/).waitFor();
    assert.equal(await matchingArchive.getAttribute('aria-pressed'), 'true');
    assert.equal(await page.getByLabel('Identifiant d’exécution', { exact: true }).inputValue(), '');
    await search.clear();
    await capture('archives');
    await role('link', 'Examiner les pressions').click();
    await page.getByText(/Résultat archivé/).waitFor();
    await page.getByText('Marge minimale aux sorties', { exact: true }).waitFor();
    assert.equal(new URL(page.url()).searchParams.get('run'), result.run_id);
    await simulate.click();
    await role('heading', 'Étude transitoire').waitFor();
    await field('Réseau').getByText('GasLib-11', { exact: true }).waitFor();
    assert.equal(new URL(page.url()).searchParams.get('network'), 'GasLib-11');
    await menu('Capacité par sortie').click();
    await field('Sortie à étudier').waitFor();
    await select('Sortie à étudier', 'exit01');
    const factor = role('spinbutton', 'Facteur maximal de soutirage');
    await factor.fill('-1');
    assert.ok(await button('Calculer').isDisabled());
    assert.ok(await button('Enregistrer la configuration JSON').isDisabled());
    assert.equal(await role('tab', 'Configuration JSON').getAttribute('aria-disabled'), 'true');
    await factor.fill('1.1');
    await select('Nœud nominé de référence', 'entry01');
    await role('spinbutton', 'Pression absolue initiale').fill('60');
    await capture('capacite');
    await role('tab', 'Configuration JSON').click();
    const payload = JSON.parse(await page.getByLabel('Nomination, sortie et paramètres de recherche (JSON)', { exact: true }).inputValue());
    assert.equal(payload.exit_id, 'exit01');
    assert.equal(payload.nomination.verification_initial_pressure_pa_abs, 6000000);
    assert.equal(payload.maximum_fraction, 1.1);
    await menu('Comparer les nominations').click();
    await field('Première nomination du réseau').waitFor();
    await field('Seconde nomination du réseau').waitFor();
    await capture('comparaison');
    await menu('Indisponibilités N-1').click();
    await field('Ouvrages indisponibles').waitFor();
    await capture('indisponibilites');
    await select('Réseau', 'GasLib-40');
    await menu('Étude transitoire').click();
    await field('Réseau').getByText('GasLib-40', { exact: true }).waitFor();
    await capture('transitoire');
    await menu('Plan de transport J/J+1').click();
    await field('Réseau du plan').getByText('GasLib-40', { exact: true }).waitFor();
    await capture('transport');
    await menu('Étude de réseau').click();
    await role('img', 'Schéma des connexions de GasLib-40').waitFor();
    await page.goto(origin + '/?network=absent');
    await page.getByRole('alert').filter({ hasText: /Réseau indisponible/ }).waitFor();
    assert.ok(await button('Vérifier la nomination').isDisabled());
    await page.goto(origin + '/?network=GasLib-40&run=' + encodeURIComponent(result.run_id));
    await page.getByText(/Résultat archivé/).waitFor();
    await role('img', 'Schéma des connexions de GasLib-11').waitFor();
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto(origin);
    await home();
    await capture('portable');
    await page.setViewportSize({ width: 390, height: 844 });
    const openNavigation = button('Ouvrir la navigation');
    await openNavigation.waitFor();
    const offset = await page.locator('#study-content').evaluate(el => getComputedStyle(el).paddingLeft);
    assert.equal(offset, '0px', 'La navigation de bureau ne doit pas réduire la vue mobile.');
    await page.locator('button[aria-label="Ouvrir la navigation"][aria-expanded="false"]').waitFor();
    await capture('mobile');
    await button('Ouvrir la navigation').focus();
    await page.keyboard.press('Enter');
    await menu('Capacité par sortie').waitFor();
    await capture('navigation');
    await menu('Capacité par sortie').click();
    await role('heading', 'Capacité par sortie').waitFor();
    await menu('Capacité par sortie').waitFor({ state: 'hidden' });
    await capture('mobile-capacite');
    await role('link', 'Ouvrir les archives').click();
    await search.waitFor();
    const mobileId = recent.getByText(compactId, { exact: true });
    await mobileId.waitFor();
    assert.equal(await mobileId.evaluate(code => getComputedStyle(code).whiteSpace), 'nowrap');
    await capture('mobile-archives');
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ dossier: result.run_id, reseaux: 2, affichages: [1440, 1280, 390], errors }));
  } catch (error) {
    if (captures) await page.screenshot({ path: join(captures, 'incident.png') });
    console.error('Écran en échec', new URL(page.url()).pathname, errors, (await page.locator('body').innerText()).slice(0, 1200));
    throw error;
  } finally { await browser.close(); }
}
run().catch(error => { console.error(error); process.exitCode = 1; });
