#!/usr/bin/env node
/*
 * Recette B08 sur une API et un front jetables, avec Playwright et Chromium.
 * GAZFLOW_FRONT_URL et GAZFLOW_API_URL désignent le front et son API v2.
 * PLAYWRIGHT_MODULE permet de sélectionner une installation de Playwright.
 * L'API du front doit être la même que celle utilisée pour importer le témoin.
 */

const assert = require('node:assert/strict');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const timeout = Number(process.env.GAZFLOW_B08_TIMEOUT_MS || 120000);

const fixture = `<network xmlns="http://gaslib.zib.de/Gas">
<nodes>
<source id="amont-b08" geoWGS84Long="2.2" geoWGS84Lat="48.82">
  <height value="25"/><gasTemperature value="288.15"/><normDensity value="0.7162"/>
</source>
<sink id="aval-b08" geoWGS84Long="2.3" geoWGS84Lat="48.85"><height value="30"/></sink>
</nodes>
<connections>
<pipe id="tube-b08" from="amont-b08" to="aval-b08">
  <length value="2000"/><diameter value="0.5"/><roughness value="0.00005"/>
  <pressureMax value="60" unit="bar"/><heatTransferCoefficient value="12"/>
</pipe>
</connections>
</network>`;

async function json(response, action) {
  assert.ok(response.ok(), `${action} : HTTP ${response.status()} · ${await response.text()}`);
  return response.json();
}

function button(page, name) {
  return page.getByRole('button', { name, exact: true });
}

function graph(page) {
  return page.getByRole('group', { name: 'Graphe du brouillon réseau' });
}

async function choose(page, field, option) {
  await page.locator('.q-select').filter({ has: page.getByText(field, { exact: true }) }).click();
  await page.getByRole('option', { name: option, exact: typeof option === 'string' }).click();
}

async function field(page, label, value) {
  await page.getByLabel(label, { exact: true }).fill(String(value));
}

async function newBranch(page, name, kind, from, to) {
  await button(page, 'Ajouter un ouvrage').click();
  await field(page, 'Identifiant de l’ouvrage', name);
  await choose(page, 'Bibliothèque d’ouvrages', kind);
  await graph(page).getByRole('button', { name: `Nœud ${from}`, exact: true }).click();
  await graph(page).getByRole('button', { name: `Nœud ${to}`, exact: true }).click();
}

async function main() {
  assert.ok(Number.isFinite(timeout) && timeout > 0);
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1240, height: 900 } });
  const page = await context.newPage();
  page.setDefaultTimeout(timeout);
  page.setDefaultNavigationTimeout(timeout);
  const errors = [];
  page.on('pageerror', failure => errors.push(failure.message));
  try {
    const { document } = await json(await page.request.post(new URL('networks/import', api).href, {
      multipart: {
        format: 'gaslib', atmosphere_pa_abs: '101325',
        net: { name: 'b08-fixture.net', mimeType: 'application/xml', buffer: Buffer.from(fixture) },
      },
    }), 'Import du témoin B08');
    const networkUri = new URL(`networks/${encodeURIComponent(document.network_id)}`, api).href;
    const url = new URL('/workspace', front);
    url.searchParams.set('network', document.network_id);
    await page.goto(url.href);
    await page.getByRole('tab', { name: 'Éditer', exact: true }).click();

    await button(page, 'Ajouter un nœud').click();
    await field(page, 'Identifiant du nœud', 'jonction-b08');
    await button(page, 'Coordonnées').click();
    await field(page, 'Longitude', 2.26);
    await field(page, 'Latitude', 48.87);

    await field(page, 'Pression nodale minimale', 0);
    await field(page, 'Pression nodale maximale', 70);
    await button(page, 'Ajouter au brouillon').click();
    await page.getByText(/Pression nodale minimale.*valeur numérique admissible/).waitFor();
    await field(page, 'Pression nodale minimale', 80);
    await button(page, 'Ajouter au brouillon').click();
    await page.getByText(/borne basse dépasse la borne haute/).waitFor();
    await field(page, 'Pression nodale minimale', 40);
    await choose(page, 'Unité de pression', 'Pa abs');
    assert.equal(await page.getByLabel('Pression nodale minimale', { exact: true }).inputValue(), '4000000');
    await choose(page, 'Unité de pression', 'bar abs');
    assert.equal(await page.getByLabel('Pression nodale minimale', { exact: true }).inputValue(), '40');

    await button(page, 'Ajouter au brouillon').click();
    await page.getByText(/Composante séparée \(jonction-b08\)/).waitFor();
    await page.getByText(/Composante sans référence de pression choisie \(jonction-b08\)/).waitFor();
    assert.ok(await button(page, 'Enregistrer la révision').isDisabled());

    await button(page, 'Schéma').click();
    await newBranch(page, 'branche-b08', 'Conduite', 'aval-b08', 'jonction-b08');
    await field(page, 'Longueur', 740);
    await field(page, 'Diamètre intérieur', 300);
    await field(page, 'Rugosité', 0.06);
    await button(page, 'Ajouter au brouillon').click();
    await page.getByText('Réseau connexe avec référence de pression choisie.', { exact: true }).waitFor();

    await newBranch(page, 'station-b08', 'Station de compression', 'amont-b08', 'jonction-b08');
    await field(page, 'Pression minimale d’entrée', 30);
    await button(page, 'Ajouter au brouillon').click();

    await graph(page).getByRole('button', { name: /Ouvrage tube-b08,/ }).click();
    await button(page, 'Séparer la conduite').click();
    await field(page, 'Identifiant du nœud de séparation', 'coupe-b08');
    await field(page, 'Identifiant de la section aval', 'tube-aval-b08');
    await field(page, 'Position depuis l’amont', 25);
    await button(page, 'Appliquer la séparation').click();
    await graph(page).getByRole('button', { name: 'Nœud coupe-b08', exact: true }).waitFor();
    await button(page, 'Annuler la dernière action').click();
    await graph(page).getByRole('button', { name: 'Nœud coupe-b08', exact: true }).waitFor({ state: 'detached' });

    const [saved] = await Promise.all([
      page.waitForResponse(item => new URL(item.url()).pathname === `/api/v2/networks/${encodeURIComponent(document.network_id)}`
        && item.request().method() === 'PUT'),
      button(page, 'Enregistrer la révision').click(),
    ]);
    const revised = await json(saved, 'Enregistrement de la révision B08');
    assert.equal(saved.request().postDataJSON().base_sha256, document.network_sha256);
    assert.notEqual(revised.network_sha256, document.network_sha256);
    assert.equal(revised.network.nodes.length, 3);
    assert.equal(revised.network.edges.length, 3);
    assert.deepEqual(revised.network.gas_sources, document.network.gas_sources);
    for (const original of document.network.nodes) {
      assert.deepEqual(revised.network.nodes.find(node => node.id === original.id), original);
    }
    assert.deepEqual(revised.network.nodes.find(node => node.id === 'jonction-b08').coordinates,
      { longitude_deg: 2.26, latitude_deg: 48.87 });
    assert.deepEqual(revised.network.edges.find(edge => edge.id === 'tube-b08'), document.network.edges[0]);
    assert.deepEqual(revised.network.nodes.find(node => node.id === 'jonction-b08').pressure_bounds_pa_abs,
      { min: 4_000_000, max: 7_000_000 });
    assert.equal(revised.network.edges.find(edge => edge.id === 'station-b08').limits.inlet_min_pressure_pa_abs, 3_000_000);

    await page.reload();
    await page.getByRole('tab', { name: 'Éditer', exact: true }).click();
    await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor();
    await choose(page, 'Comparer le brouillon à', new RegExp(`^${document.network_sha256.slice(0, 12)}`));
    await page.getByText('Ouvrage · station-b08', { exact: true }).waitFor();
    await button(page, 'Rouvrir cette révision').click();
    await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor({ state: 'detached' });
    const readback = await json(await page.request.get(networkUri), 'Lecture du réseau après réouverture locale');
    assert.equal(readback.network_sha256, revised.network_sha256);
    await page.evaluate(() => localStorage.removeItem('gazflow.network-revisions.v1'));
    await page.reload();
    await page.getByRole('tab', { name: 'Éditer', exact: true }).click();
    await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor();
    await choose(page, 'Comparer le brouillon à', new RegExp(`^Serveur r[0-9]+ · ${document.network_sha256.slice(0, 12)}`));
    await page.getByText('Métadonnées de l’import sélectionné', { exact: true }).waitFor();
    await page.getByText('Ouvrage · station-b08', { exact: true }).waitFor();
    await button(page, 'Rouvrir cette révision').click();
    await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor({ state: 'detached' });
    const durable = await json(await page.request.get(networkUri), 'Lecture après réouverture depuis SQLite');
    assert.equal(durable.network_sha256, revised.network_sha256);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ reseau: document.network_id, revision_initiale: document.network_sha256,
      revision_enregistree: revised.network_sha256, noeuds: revised.network.nodes.length,
      ouvrages: revised.network.edges.length, reouverture_locale: true, reouverture_serveur_apres_effacement_local: true }, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(0, 2200));
    process.exitCode = 1;
  } finally {
    await browser.close();
  }
}

main().catch(failure => {
  console.error(failure);
  process.exitCode = 1;
});
