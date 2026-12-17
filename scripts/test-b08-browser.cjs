#!/usr/bin/env node
/*
 * Recette B08 sur une API et un front jetables, avec Playwright et Chromium.
 * GAZFLOW_FRONT_URL et GAZFLOW_API_URL désignent le front et son API v2.
 * PLAYWRIGHT_MODULE permet de sélectionner une installation de Playwright.
 * L'API du front doit être la même que celle utilisée pour importer le témoin.
 */

const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const timeout = Number(process.env.GAZFLOW_B08_TIMEOUT_MS || 120000);
const fullR01 = process.env.GAZFLOW_R01 === '1';
const token = fullR01 ? process.env.GAZFLOW_D06_EDITOR_TOKEN : undefined;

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

function csvFixture(minimum = 'pressure_min[bar]', maximum = 'pressure_max[bar]') {
  return {
    'manifest.csv': 'key,value\nformat,gazflow-tables/1\nseparator,","\n',
    'nodes.csv': [
      `id,role,elevation[m],longitude[deg],latitude[deg],${minimum},${maximum}`,
      'amont-b08,entry,25,2.2,48.82,42.5,65.75',
      'aval-b08,exit,30,2.3,48.85,40.25,69.5', '',
    ].join('\n'),
    'pipes.csv': 'id,from,to,length[km],diameter[mm],roughness[mm],pressure_max[MPa],heat_transfer[W/m2/K]\n'
      + 'tube-b08,amont-b08,aval-b08,2.125,500,0.125,6.5,12\n',
  };
}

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

async function signIn(page) {
  if (!token) return;
  await page.getByLabel('Jeton personnel').fill(token);
  await button(page, 'Ouvrir les études').click();
}

async function openTableImport(page) {
  await page.goto(new URL('/import', front).href);
  await signIn(page);
  await page.getByRole('tab', { name: 'Tables CSV', exact: true }).click();
}

async function submitTables(page, files) {
  await page.locator('.q-file').filter({
    has: page.getByText('Fichiers CSV du réseau et de son cas', { exact: true }),
  }).locator('input[type=file]').setInputFiles(Object.entries(files).map(([name, text]) => ({
    name, mimeType: 'text/csv', buffer: Buffer.from(text),
  })));
  const [response] = await Promise.all([
    page.waitForResponse(item => new URL(item.url()).pathname === '/api/v2/networks/import'
      && item.request().method() === 'POST'),
    button(page, 'Importer').click(),
  ]);
  return response;
}

async function importR01(page) {
  await openTableImport(page);
  const diagnostics = [
    { files: csvFixture('pressure_min'), column: 'pressure_min', reason: /unité absente/ },
    { files: csvFixture(undefined, 'pressure_max[barg]'), column: 'pressure_max', reason: /unité barg refusée/ },
  ];
  const rejected = [];
  for (const { files, column, reason } of diagnostics) {
    const response = await submitTables(page, files);
    assert.equal(response.status(), 400, `${column} : le serveur doit refuser cette borne`);
    const problem = await response.json();
    assert.equal(problem.field, 'nodes.csv:1');
    assert.match(problem.reason, new RegExp(`colonne ${column}:`));
    assert.match(problem.reason, reason);
    await page.getByRole('alert').filter({ hasText: 'nodes.csv:1' }).filter({ hasText: reason }).waitFor();
    assert.equal(await page.getByRole('link', { name: 'Voir le réseau', exact: true }).count(), 0);
    rejected.push({ champ: problem.field, colonne: column, motif: problem.reason });
  }
  const accepted = await submitTables(page, csvFixture());
  assert.equal(accepted.status(), 201);
  const { document, table_report } = await json(accepted, 'Import de tables R01');
  assert.equal(table_report.format, 'gazflow-tables/1');
  assert.deepEqual(document.network.nodes.find(node => node.id === 'amont-b08').pressure_bounds_pa_abs,
    { min: 4_250_000, max: 6_575_000 });
  assert.deepEqual(document.network.nodes.find(node => node.id === 'aval-b08').coordinates,
    { longitude_deg: 2.3, latitude_deg: 48.85 });
  const pipe = document.network.edges.find(edge => edge.id === 'tube-b08');
  assert.equal(pipe.length_m, 2125);
  assert.equal(pipe.diameter_m, 0.5);
  assert.equal(pipe.roughness_m, 0.000125);
  assert.equal(pipe.pressure_max_pa_abs, 6_500_000);
  await page.getByRole('link', { name: 'Voir le réseau', exact: true }).click();
  await page.waitForURL(url => url.searchParams.get('network') === document.network_id && url.pathname === '/map');
  return { document, rejected };
}

async function importB08(page) {
  const { document } = await json(await page.request.post(new URL('networks/import', api).href, {
    multipart: {
      format: 'gaslib', atmosphere_pa_abs: '101325',
      net: { name: 'b08-fixture.net', mimeType: 'application/xml', buffer: Buffer.from(fixture) },
    },
  }), 'Import du témoin B08');
  const url = new URL('/workspace', front);
  url.searchParams.set('network', document.network_id);
  await page.goto(url.href);
  return { document, rejected: [] };
}

function readTables(zipPath) {
  return JSON.parse(execFileSync(process.env.PYTHON || 'python3', ['-B', '-c', [
    'import json, sys, zipfile',
    'with zipfile.ZipFile(sys.argv[1]) as archive:',
    '    entries = archive.infolist()',
    '    names = {item.filename for item in entries}',
    '    if len(names) != len(entries) or not {"manifest.csv","nodes.csv","pipes.csv","stations.csv"} <= names:',
    '        raise ValueError("Tables manquantes ou répétées")',
    '    if sum(item.file_size for item in entries) > 1024 * 1024 or any("/" in name or not name.endswith(".csv") for name in names):',
    '        raise ValueError("Pièces inattendues dans le ZIP des tables")',
    '    print(json.dumps({item.filename: archive.read(item).decode("utf-8") for item in entries}))',
  ].join('\n'), zipPath], { stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 2 * 1024 * 1024, timeout: 5000 }));
}

function canonicalNetwork(network) {
  const byId = (a, b) => a.id.localeCompare(b.id);
  return { ...network, nodes: [...network.nodes].sort(byId), edges: [...network.edges].sort(byId) };
}

async function roundtripR01(page, revised) {
  const [response, download] = await Promise.all([
    page.waitForResponse(item => new URL(item.url()).pathname.endsWith('/tables') && item.request().method() === 'POST'),
    page.waitForEvent('download'),
    button(page, 'Exporter les tables CSV').click(),
  ]);
  assert.equal(response.status(), 200);
  assert.deepEqual(response.request().postDataJSON(), { base_sha256: revised.network_sha256 });
  const tables = readTables(await download.path());
  assert.match(tables['nodes.csv'].split('\n')[0], /longitude\[deg\],latitude\[deg\],pressure_min\[Pa\],pressure_max\[Pa\]/);
  assert.match(tables['pipes.csv'].split('\n')[0], /length\[m\],diameter\[m\],roughness\[m\],pressure_max\[Pa\]/);
  assert.match(tables['stations.csv'].split('\n')[0], /inlet_min_pressure\[Pa\],outlet_max_pressure\[Pa\]/);

  await openTableImport(page);
  const reimported = await submitTables(page, tables);
  assert.equal(reimported.status(), 201);
  const receipt = await json(reimported, 'Réimport du dossier SI R01');
  assert.deepEqual(canonicalNetwork(receipt.document.network), canonicalNetwork(revised.network));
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
  if (fullR01) {
    for (const url of [front, api]) {
      assert.ok(url.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(url.hostname)
        && !url.username && !url.password && !url.search && !url.hash, 'Une installation locale jetable est requise');
    }
  }
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1240, height: 900 } });
  const page = await context.newPage();
  page.setDefaultTimeout(timeout);
  page.setDefaultNavigationTimeout(timeout);
  const errors = [];
  page.on('pageerror', failure => errors.push(failure.message));
  try {
    const { document, rejected } = fullR01 ? await importR01(page) : await importB08(page);
    const networkUri = new URL(`networks/${encodeURIComponent(document.network_id)}`, api).href;
    const options = token ? { headers: { Authorization: 'Bearer ' + token } } : undefined;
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

    if (fullR01) {
      await graph(page).getByRole('button', { name: /Ouvrage branche-b08,/ }).click();
      assert.equal(await page.getByLabel('Longueur', { exact: true }).inputValue(), '740');
      await field(page, 'Longueur', 915);
      await field(page, 'Pression maximale de la conduite', 62.5);
      await choose(page, 'Unité de pression', 'Pa abs');
      assert.equal(await page.getByLabel('Pression maximale de la conduite', { exact: true }).inputValue(), '6250000');
      await choose(page, 'Unité de pression', 'bar abs');
      assert.equal(await page.getByLabel('Pression maximale de la conduite', { exact: true }).inputValue(), '62.5');
      await button(page, 'Appliquer au brouillon').click();
    }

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
    if (fullR01) {
      const edited = revised.network.edges.find(edge => edge.id === 'branche-b08');
      const station = revised.network.edges.find(edge => edge.id === 'station-b08');
      assert.deepEqual([edited.kind, edited.from, edited.to], ['pipe', 'aval-b08', 'jonction-b08']);
      assert.deepEqual([station.kind, station.from, station.to], ['compressor_station', 'amont-b08', 'jonction-b08']);
      assert.equal(edited.length_m, 915);
      assert.equal(edited.diameter_m, 0.3);
      assert.equal(edited.pressure_max_pa_abs, 6_250_000);
    }

    await page.reload();
    await signIn(page);
    await page.getByRole('tab', { name: 'Éditer', exact: true }).click();
    await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor();
    await choose(page, 'Comparer le brouillon à', new RegExp(`^${document.network_sha256.slice(0, 12)}`));
    await page.getByText('Ouvrage · station-b08', { exact: true }).waitFor();
    await button(page, 'Rouvrir cette révision').click();
    await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor({ state: 'detached' });
    const readback = await json(await page.request.get(networkUri, options), 'Lecture du réseau après réouverture locale');
    assert.equal(readback.network_sha256, revised.network_sha256);
    await page.evaluate(() => localStorage.removeItem('gazflow.network-revisions.v1'));
    await page.reload();
    await signIn(page);
    await page.getByRole('tab', { name: 'Éditer', exact: true }).click();
    await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor();
    await choose(page, 'Comparer le brouillon à', new RegExp(`^Serveur r[0-9]+ · ${document.network_sha256.slice(0, 12)}`));
    await page.getByText('Métadonnées de l’import sélectionné', { exact: true }).waitFor();
    await page.getByText('Ouvrage · station-b08', { exact: true }).waitFor();
    await button(page, 'Rouvrir cette révision').click();
    await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor({ state: 'detached' });
    const durable = await json(await page.request.get(networkUri, options), 'Lecture après réouverture depuis SQLite');
    assert.equal(durable.network_sha256, revised.network_sha256);
    if (fullR01) {
      assert.deepEqual(durable.network, revised.network);
      await choose(page, 'Comparer le brouillon à', new RegExp(`^Serveur r[0-9]+ · ${revised.network_sha256.slice(0, 12)}`));
      await button(page, 'Rouvrir cette révision').click();
      await graph(page).getByRole('button', { name: 'Nœud jonction-b08', exact: true }).waitFor();
      await graph(page).getByRole('button', { name: /Ouvrage branche-b08,/ }).click();
      assert.equal(await page.getByLabel('Longueur', { exact: true }).inputValue(), '915');
      assert.equal(await page.getByLabel('Pression maximale de la conduite', { exact: true }).inputValue(), '62.5');
      await roundtripR01(page, revised);
    }
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ reseau: document.network_id, revision_initiale: document.network_sha256,
      revision_enregistree: revised.network_sha256, noeuds: revised.network.nodes.length,
      ouvrages: revised.network.edges.length, reouverture_locale: true, reouverture_serveur_apres_effacement_local: true,
      ...(fullR01 ? { protocole: 'R01', import_interface: true, bornes_csv_refusees: rejected,
        edition_conduite: true, unites_si_reimportees: true } : {}) }, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(0, 2200));
    process.exitCode = 1;
  } finally {
    await browser.close();
  }
}

if (require.main === module) main().catch(failure => {
  console.error(failure);
  process.exitCode = 1;
});
module.exports = { csvFixture, readTables };
