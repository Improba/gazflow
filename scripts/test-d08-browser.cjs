#!/usr/bin/env node
/*
 * Recette D08 sur un serveur de recette, réseau D04 exact et état produit par prepare.py.
 * GAZFLOW_D08_STATE, GAZFLOW_D08_NETWORK et PLAYWRIGHT_MODULE désignent les fichiers de recette.
 * GAZFLOW_D08_EDITOR_TOKEN est requis lorsque le serveur est protégé.
 */
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const token = process.env.GAZFLOW_D08_EDITOR_TOKEN;
const shellNetwork = `<network xmlns="http://gaslib.zib.de/Gas">
<nodes><source id="inlet"><height value="0"/><gasTemperature value="288.15"/><normDensity value="0.7162"/></source>
<sink id="outlet"><height value="0"/></sink></nodes>
<connections><pipe id="pipe" from="inlet" to="outlet"><length value="1000"/><diameter value="0.5"/><roughness value="0.0005"/></pipe></connections>
</network>`;
const button = (page, name) => page.getByRole('button', { name, exact: true });

async function json(response, action) {
  assert.ok(response.ok(), `${action} · HTTP ${response.status()} · ${await response.text()}`);
  return response.json();
}

async function load(page, label, name, data) {
  const attachment = page.locator('.q-file').filter({ has: page.getByText(label, { exact: true }) });
  await attachment.locator('input[type=file]').setInputFiles({
    name, mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(data)),
  });
}

function nomination(id, from, until, issued, value) {
  return { schema_version: 'gazflow-plan-nomination/v1', id, source: 'Témoin D08',
    from_utc: from, until_utc: until, issued_at_utc: issued,
    mass_profiles_kg_s: { outlet: [{ time_s: 0, value }] } };
}

async function run(page, plans) {
  await button(page, 'Rejouer les plans').click();
  await page.waitForFunction(count => document.querySelectorAll('[data-stock]').length === count, plans);
}

async function exportDossier(page) {
  const [download] = await Promise.all([page.waitForEvent('download'), button(page, 'Exporter le dossier calculé').click()]);
  return JSON.parse(await fs.readFile(await download.path(), 'utf8'));
}

const utc = milliseconds => new Date(milliseconds).toISOString().replace('.000Z', 'Z');

async function main() {
  const initial = JSON.parse(await fs.readFile(process.env.GAZFLOW_D08_STATE, 'utf8'));
  const network = JSON.parse(await fs.readFile(process.env.GAZFLOW_D08_NETWORK, 'utf8'));
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  const timeout = Number(process.env.GAZFLOW_D08_TIMEOUT_MS || 120000);
  const headers = { Accept: 'application/json', ...(token ? { Authorization: `Bearer ${token}` } : {}) };
  const context = await browser.newContext({ acceptDownloads: true, timezoneId: 'UTC' });
  const page = await context.newPage();
  page.setDefaultTimeout(timeout);
  const errors = [];
  page.on('pageerror', failure => errors.push(failure.message));
  try {
    const { document: original } = await json(await page.request.post(new URL('networks/import', api).href, {
      headers,
      multipart: { format: 'gaslib', atmosphere_pa_abs: '101325',
        net: { name: 'd08-fixture.net', mimeType: 'application/xml', buffer: Buffer.from(shellNetwork) } },
    }), 'Import du réseau de recette');
    const actual = await json(await page.request.put(new URL(`networks/${original.network_id}`, api).href, {
      headers, data: { base_sha256: original.network_sha256, network },
    }), 'Installation du réseau exact D04');
    assert.equal(actual.network_sha256, initial.network_sha256);

    await page.goto(new URL('/transport-plan', front).href);
    if (token) {
      await page.getByLabel('Jeton personnel').fill(token);
      await button(page, 'Ouvrir les études').click();
    }
    if (await page.getByLabel('Réseau du plan', { exact: true }).inputValue() !== actual.network_id) {
      await page.locator('.q-select').filter({ has: page.getByText('Réseau du plan', { exact: true }) }).click();
      await page.getByRole('option', { name: actual.network_id, exact: true }).click();
    }
    const stale = structuredClone(initial);
    stale.estimation.pressure_age_ms = 61000;
    await load(page, 'État de départ daté', 'perime.json', stale);
    await page.getByRole('alert').filter({ hasText: /état estimé périmé/i }).waitFor();
    await load(page, 'État de départ daté', 'etat-d08.json', initial);
    await page.getByText(/État estimé du/).waitFor();

    const start = Date.parse(initial.time_utc);
    const boundary = utc(start + 86400000);
    const end = utc(start + 2 * 86400000);
    const rate = initial.initial.conditions.mass_injection_kg_s.outlet;
    await load(page, 'Nomination J', 'J.json', nomination('D08-J-v1', initial.time_utc, boundary, initial.time_utc, rate));
    await load(page, 'Nomination J+1', 'J1.json', nomination('D08-J1-v1', boundary, end, initial.time_utc, rate));
    await page.getByText('Journée gazière datée', { exact: true }).click();
    await page.getByLabel('Date de début', { exact: true }).fill(initial.time_utc.slice(0, 10));
    await page.getByLabel('Heure de début locale', { exact: true }).fill(initial.time_utc.slice(11, 16));
    await page.getByLabel('Fuseau IANA', { exact: true }).fill('UTC');
    await page.getByLabel('Instant de renomination', { exact: true }).fill('86400');
    await button(page, 'Geler la référence et le passé').click();
    await button(page, 'Retirer la variante 2').click();
    await button(page, 'Retirer la variante 1').click();
    await run(page, 1);
    const before = await exportDossier(page);
    const previous = before.executions[0];
    assert.match(previous.request.calendar_origin.source, /^D08 · [a-f0-9]{64}$/);

    await button(page, 'Repartir d’une copie modifiable').click();
    const syntheticD03 = {
      schema_version: 'gazflow-plan-forecast/d03-v1', id: 'D03-D08-test',
      network_sha256: initial.network_sha256, issued_at_utc: initial.time_utc,
      source: 'Prévision synthétique de recette au format D03',
      nodes: { outlet: { series: 'distribution-idf', method: 'calendar_residual', allocation_fraction: 1,
        pcs_0c_mj_per_kg: 64, slots: Array.from({ length: 48 }, (_, hour) => ({
          start_utc: utc(start + hour * 3600000), prediction_mwh_pcs_0c: (-rate + (hour ? .01 : 0)) * 64,
          last_input_receipt_utc: initial.time_utc,
        })) } },
    };
    await load(page, 'Prévision de soutirage datée', 'd03.json', syntheticD03);
    await page.getByText('Utiliser la prévision aux nœuds couverts à la place des nominations', { exact: true }).click();
    await button(page, 'Geler la référence et le passé').click();
    await button(page, 'Retirer la variante 2').click();
    await page.getByLabel('Origine du changement 1', { exact: true }).fill('Nouvelle nomination disponible à la décision');
    const accepted = nomination('D08-J1-v2', boundary, end, initial.estimation.decision_utc, rate - .02);
    await load(page, 'Renomination 1', 'future.json', {
      ...accepted, issued_at_utc: utc(Date.parse(initial.estimation.decision_utc) + 1000),
    });
    await button(page, 'Rejouer les plans').click();
    await page.getByRole('alert').filter({ hasText: /disponible à l’instant de décision/ }).waitFor();
    await load(page, 'Renomination 1', 'reçue.json', accepted);
    await run(page, 2);
    const analysisLink = page.getByRole('link', { name: 'Analyser le calcul archivé', exact: true });
    const mapLink = page.getByRole('link', { name: 'Voir le calcul sur la carte', exact: true });
    assert.equal(await analysisLink.count(), 0);
    assert.equal(await mapLink.count(), 0);
    await button(page, 'Examiner les sorties de Renomination').click();
    await page.getByRole('heading', { name: 'Sorties du plan · Renomination', exact: true }).waitFor();
    await page.getByRole('region', { name: 'Analyse des résultats transitoires', exact: true }).waitFor();
    await button(page, 'Fermer l’analyse').click();

    const archiveAction = button(page, 'Archiver pour décision').last();
    await archiveAction.click();
    await page.getByRole('link', { name: /^Décision sur transient-/ }).waitFor();
    const planUrl = page.url();
    await analysisLink.click();
    const leaving = page.getByRole('dialog').filter({ hasText: 'Quitter le plan ?' });
    await leaving.getByRole('button', { name: 'Rester sur le plan', exact: true }).click();
    await leaving.waitFor({ state: 'hidden' });
    assert.equal(page.url(), planUrl);
    const after = await exportDossier(page);
    assert.deepEqual(after.plan.initial, before.plan.initial);
    assert.equal(after.plan.useD03ForNominatedNodes, true);
    const [reference, variant] = after.executions;
    assert.equal(reference.request.boundary_profiles.mass_injection_kg_s.outlet.points[1].value, rate - .01);
    assert.notEqual(reference.request.calendar_origin.source, previous.request.calendar_origin.source);
    assert.notEqual(variant.request.calendar_origin.source, reference.request.calendar_origin.source);
    const archive = await json(await page.request.get(new URL(`runs/${variant.decisionRunId}/export`, api).href, { headers }), 'Archive proposée');
    assert.deepEqual(archive.result.calendar_origin, variant.request.calendar_origin);
    assert.equal(archive.result.model_stamp.boundaries_sha256, variant.report.model_stamp.boundaries_sha256);

    for (const [link, pathname] of [[analysisLink, '/transient'], [mapLink, '/map']]) {
      const target = new URL(await link.getAttribute('href'), front);
      assert.equal(target.pathname, pathname);
      assert.equal(target.searchParams.get('run'), variant.decisionRunId);
    }
    await analysisLink.click();
    const summary = page.locator('.summary-panel').filter({
      has: page.getByRole('heading', { name: 'Résultat du calcul', exact: true }),
    });
    await summary.getByText(variant.decisionRunId, { exact: false }).waitFor();
    await page.goBack();
    await page.getByRole('heading', { name: 'Plan de transport J/J+1', exact: true }).waitFor();

    await load(page, 'Ouvrir un dossier de plan', 'archive-declaree.json', after);
    await page.getByText(`Archive déclarée ${variant.decisionRunId}`, { exact: true }).waitFor();
    assert.equal(await analysisLink.count(), 0);
    assert.equal(await mapLink.count(), 0);

    await load(page, 'Ouvrir un dossier de plan', 'original.json', before);
    await page.getByText('Résultat déclaré dans le dossier').waitFor();
    const [reread] = await Promise.all([
      page.waitForResponse(item => new URL(item.url()).pathname === `/api/v2/jobs/${previous.id}`),
      button(page, 'Relire les calculs').click(),
    ]);
    assert.deepEqual((await json(reread, 'Version initiale archivée')).result.calendar_origin, previous.request.calendar_origin);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({ plan_antérieur: previous.request.calendar_origin.source,
      plan_proposé: variant.request.calendar_origin.source, archive: variant.decisionRunId,
      réseau_sha256: actual.network_sha256, rejet_état_périmé: true, rejet_renomination_future: true }, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(-4300));
    process.exitCode = 1;
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
