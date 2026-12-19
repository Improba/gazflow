#!/usr/bin/env node
/*
 * Recette D08 sur un serveur de recette, réseau D04 exact et état produit par prepare.py.
 * GAZFLOW_D08_STATE, GAZFLOW_D08_NETWORK et PLAYWRIGHT_MODULE désignent les fichiers de recette.
 * GAZFLOW_D08_EDITOR_TOKEN est requis lorsque le serveur est protégé.
 */
const assert = require('node:assert/strict');
const { execFileSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs/promises');
const { join } = require('node:path');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const token = process.env.GAZFLOW_D08_EDITOR_TOKEN;
const shellNetwork = `<network xmlns="http://gaslib.zib.de/Gas">
<nodes><source id="inlet"><height value="0"/><gasTemperature value="288.15"/><normDensity value="0.7162"/></source>
<sink id="outlet"><height value="0"/></sink></nodes>
<connections><pipe id="pipe" from="inlet" to="outlet"><length value="1000"/><diameter value="0.5"/><roughness value="0.0005"/></pipe></connections>
</network>`;
const button = (page, name) => page.getByRole('button', { name, exact: true });
const apiRun = (id, part) => new URL(`runs/${encodeURIComponent(id)}/${part}`, api).href;
const sha256 = value => createHash('sha256').update(value).digest('hex');
const runId = /^transient-[a-f0-9]{32}$/;
const revision = /^[a-f0-9]{64}$/;
const uuid = '[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}';

async function json(response, action) {
  assert.ok(response.ok(), `${action} · HTTP ${response.status()} · ${await response.text()}`);
  return response.json();
}

async function authenticate(page) {
  if (!token) return;
  await page.getByLabel('Jeton personnel').fill(token);
  await button(page, 'Ouvrir les études').click();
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

async function exportDossier(page, label = 'Exporter le dossier calculé') {
  const [download] = await Promise.all([page.waitForEvent('download'), button(page, label).click()]);
  return JSON.parse(await fs.readFile(await download.path(), 'utf8'));
}

function digestJson(value) {
  return sha256(JSON.stringify(value, (_key, item) => item && typeof item === 'object' && !Array.isArray(item)
    ? Object.fromEntries(Object.entries(item).sort(([first], [second]) => first < second ? -1 : Number(first > second)))
    : item));
}

function studyParts(bytes) {
  const reader = join(__dirname, 'validate-demo-studies.py');
  return JSON.parse(execFileSync('python3', ['-B', '-c', `
import json, runpy, sys

parts = runpy.run_path(sys.argv[1])['archive_parts'](sys.stdin.buffer.read())
print(json.dumps({name: json.loads(parts[name + '.json'])
                  for name in ('manifest', 'network', 'scenario', 'calendar', 'publication')}))
`, reader], { input: bytes, encoding: 'utf8' }));
}

async function studyZip(page, id, headers) {
  const response = await page.request.get(apiRun(id, 'study'), { headers: { ...headers, Accept: 'application/zip' } });
  assert.ok(response.ok(), `Dossier ZIP ${id} · HTTP ${response.status()}`);
  assert.match(response.headers()['content-type'], /^application\/zip(?:;|$)/);
  return response.body();
}

async function pendingReview(page, id, headers) {
  const review = await json(await page.request.get(apiRun(id, 'approval'), { headers }), 'État de validation D06');
  assert.equal(review.run_id, id);
  assert.match(review.revision_sha256, revision);
  assert.equal(review.approval, null, 'L’archivage et le rejeu laissent le résultat en attente de validation.');
  return review;
}

async function replayProposal(page, headers, protectedServer, variant, proposed, document) {
  const archiveId = variant.decisionRunId;
  assert.match(archiveId, runId);
  assert.match(variant.variantId, new RegExp(`^${uuid}$`));
  assert.match(variant.id, new RegExp(`^c10-${uuid}$`));
  const originalReview = protectedServer ? await pendingReview(page, archiveId, headers) : null;
  const bytes = await studyZip(page, archiveId, headers);
  const { manifest, network, scenario, calendar, publication } = studyParts(bytes);
  const request = variant.request;
  assert.equal(scenario.source, request.calendar_origin.source);
  assert.equal(scenario.start_utc, request.calendar_origin.start_utc);
  assert.equal(scenario.request.duration_s, request.duration_s);
  assert.deepEqual(scenario.request.boundary_profiles.mass_injection_kg_s, request.boundary_profiles.mass_injection_kg_s);
  // archive_parts checks the bytes of network.json against the manifest.
  // The model stamp instead follows the typed network's serialization order.
  assert.deepEqual(network, document.network, 'Le réseau archivé diffère de la révision installée.');
  assert.equal(proposed.model_stamp.network_sha256, document.network_sha256);
  assert.equal(calendar.status, 'converged');
  assert.deepEqual(calendar.output_times_s, request.output_times_s);
  assert.equal(calendar.accepted_times_s.length, proposed.accepted_step_count);
  assert.equal(calendar.accepted_times_s.at(-1), request.duration_s);
  assert.deepEqual(publication.times_s, proposed.accepted_steps.map(step => step.time_s));
  assert.equal(publication.status, 'complete');
  assert.equal(publication.output_mode, request.output_mode);
  assert.equal(proposed.accepted_steps.at(-1)?.linepack_kg, variant.outcome.finalStock);
  assert.ok(Number.isFinite(proposed.summary?.residual?.absolute_kg), 'Bilan de masse disponible sur le témoin.');
  assert.deepEqual(proposed.summary, variant.report.summary);

  const runs = [];
  const approvals = originalReview ? [originalReview] : null;
  const summary = page.locator('.summary-panel').filter({
    has: page.getByRole('heading', { name: 'Résultat du calcul', exact: true }),
  });
  for (let attempt = 0; attempt < 2; attempt++) {
    await page.goto(new URL('/transient', front).href);
    await authenticate(page);
    await page.locator('input[accept*=".zip"]').setInputFiles({
      name: `${archiveId}.zip`, mimeType: 'application/zip', buffer: bytes,
    });
    const [response] = await Promise.all([
      page.waitForResponse(item => item.url() === new URL('/api/v2/studies/replay', front).href
        && item.request().method() === 'POST'),
      button(page, 'Rejouer le ZIP').click(),
    ]);
    const result = await json(response, `Rejeu de la proposition archivée ${attempt + 1}`);
    assert.match(result.run_id, runId);
    assert.notEqual(result.run_id, archiveId);
    assert.ok(!runs.includes(result.run_id), 'Chaque rejeu doit produire une exécution distincte.');
    runs.push(result.run_id);
    await page.waitForURL(url => url.searchParams.get('run') === result.run_id);
    await summary.getByText(result.run_id, { exact: false }).waitFor();
    for (const field of ['status', 'reason', 'calendar_origin', 'model_stamp', 'initial_equilibrium',
      'output_mode', 'accepted_step_count', 'last_accepted_time_s', 'accepted_steps', 'summary']) {
      assert.deepEqual(result[field], proposed[field], `Écart du rejeu sur ${field}`);
    }
    const saved = await json(await page.request.get(apiRun(result.run_id, 'export'), { headers }), 'Résultat du rejeu archivé');
    assert.deepEqual(saved.result, result);
    const replayParts = studyParts(await studyZip(page, result.run_id, headers));
    assert.deepEqual(replayParts.manifest, manifest, 'Les composants archivés du rejeu ont changé.');
    if (approvals) approvals.push(await pendingReview(page, result.run_id, headers));
  }
  if (approvals) {
    assert.deepEqual(await pendingReview(page, archiveId, headers), originalReview);
    assert.equal(new Set(approvals.map(review => review.revision_sha256)).size, 3);
  }
  return { variante_id: variant.variantId, calcul_id: variant.id, zip_sha256: sha256(bytes),
    exécutions: runs, demande_sha256: digestJson(scenario.request), calendrier_sha256: digestJson(calendar),
    projections_sha256: digestJson(proposed.accepted_steps), bilan_sha256: digestJson(proposed.summary),
    approbations: approvals };
}

const utc = milliseconds => new Date(milliseconds).toISOString().replace('.000Z', 'Z');

// Exercise the real C10 dossier reader while the archived D08 version is still open.
async function checkFutureForecast(page, dossier, stale) {
  const { plan } = dossier;
  const future = structuredClone(plan.forecast);
  future.id += '-v2';
  future.issued_at_utc = utc(Date.parse(plan.initial.estimation.decision_utc) + 1000);
  // The format forbids issuing a forecast for a slot already in progress.
  future.nodes.outlet.slots.shift();
  const changed = structuredClone(future);
  changed.nodes.outlet.slots[0].prediction_mwh_pcs_0c += 8;
  const emission = 'La prévision doit être émise au plus tard au début de J.';
  const age = 'État estimé périmé ou publié après la décision.';
  const rejections = [];
  let exported;
  // Alternate errors so an alert left from the previous load cannot satisfy the wait.
  for (const [file, replacement, expected] of [
    ['future.json', { forecast: future }, emission],
    ['age61.json', { initial: stale }, age],
    ['future-modifiee.json', { forecast: changed }, emission],
  ]) {
    await load(page, 'Ouvrir un dossier de plan', file, {
      ...dossier, plan: { ...plan, ...replacement },
    });
    const alert = page.getByRole('alert').filter({ hasText: expected });
    await alert.waitFor();
    rejections.push((await alert.innerText()).trim());
    // Export the current, editable snapshot as well as the last calculation.
    exported = await exportDossier(page, 'Exporter le dossier de plan');
    assert.deepEqual(exported, dossier);
    assert.deepEqual(await exportDossier(page), dossier);
  }
  return { 'prevision-v1': plan.forecast, 'prevision-v2': future,
    'prevision-v2-modifiee': changed, 'etat-61s': stale,
    'dossier-v1': dossier, 'dossier-apres': exported, refus: rejections };
}

async function saveR13(directory, files, summary) {
  await fs.mkdir(directory, { mode: 0o700 });
  const checksums = {};
  for (const [name, value] of Object.entries(files)) {
    const bytes = JSON.stringify(value);
    await fs.writeFile(join(directory, name + '.json'), bytes, { flag: 'wx', mode: 0o600 });
    checksums[name] = sha256(bytes);
  }
  await fs.writeFile(join(directory, 'controle.json'), JSON.stringify({
    schema: 'gazflow-d08-r13/v1', sha256: checksums, resume_sha256: digestJson(summary),
  }), { flag: 'wx', mode: 0o600 });
}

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
    const identity = await json(await page.request.get(new URL('identity', api).href, { headers }), 'Identité D06');
    assert.equal(typeof identity.protected, 'boolean');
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
    await authenticate(page);
    if (await page.getByLabel('Réseau du plan', { exact: true }).inputValue() !== actual.network_id) {
      await page.locator('.q-select').filter({ has: page.getByText('Réseau du plan', { exact: true }) }).click();
      await page.getByRole('option', { name: actual.network_id, exact: true }).click();
    }
    const r13 = process.env.GAZFLOW_D08_R13_DIR;
    if (r13) {
      assert.equal(Date.parse(initial.time_utc), 108000000);
      assert.equal(initial.estimation.decision_utc, initial.time_utc);
      assert.equal(initial.estimation.pressure_age_ms, 60000);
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

    const proposalRow = page.getByRole('row').filter({ has: button(page, 'Examiner les sorties de Renomination') });
    await proposalRow.getByText('Tous les pas concordent jusqu’à la coupure', { exact: true }).waitFor();
    const [submission] = await Promise.all([
      page.waitForResponse(item => item.url() === new URL('/api/v2/simulate/transient', front).href
        && item.request().method() === 'POST'),
      button(proposalRow, 'Archiver pour décision').click(),
    ]);
    const proposed = await json(submission, 'Calcul de l’archive proposée');
    await page.getByRole('link', { name: `Décision sur ${proposed.run_id}`, exact: true }).waitFor();
    const planUrl = page.url();
    await analysisLink.click();
    const leaving = page.getByRole('dialog').filter({ hasText: 'Quitter le plan ?' });
    await leaving.getByRole('button', { name: 'Rester sur le plan', exact: true }).click();
    await leaving.waitFor({ state: 'hidden' });
    assert.equal(page.url(), planUrl);
    const after = await exportDossier(page);
    assert.deepEqual(after.plan.initial, before.plan.initial);
    assert.equal(after.plan.useD03ForNominatedNodes, true);
    assert.deepEqual(after.plan.forecast, syntheticD03);
    assert.deepEqual(after.plan.nominations, before.plan.nominations);
    assert.deepEqual(after.plan.variants[0].nomination, accepted);
    const [reference, variant] = after.executions;
    assert.equal(reference.request.boundary_profiles.mass_injection_kg_s.outlet.points[1].value, rate - .01);
    assert.notEqual(reference.request.calendar_origin.source, previous.request.calendar_origin.source);
    assert.notEqual(variant.request.calendar_origin.source, reference.request.calendar_origin.source);
    assert.equal(variant.variantId, after.plan.variants[0].id);
    assert.equal(variant.decisionRunId, proposed.run_id);
    assert.equal(variant.request.calendar_origin.source, 'D08 · ' + digestJson({
      plan: after.plan, selected_variant: variant.variantId,
    }));
    assert.deepEqual(submission.request().postDataJSON(), variant.request);
    const archive = await json(await page.request.get(apiRun(variant.decisionRunId, 'export'), { headers }), 'Archive proposée');
    assert.equal(archive.network_id, actual.network_id);
    assert.deepEqual(archive.result, proposed);
    assert.deepEqual(archive.result.calendar_origin, variant.request.calendar_origin);
    assert.deepEqual(archive.result.model_stamp, variant.report.model_stamp);
    const evidence = r13 ? await checkFutureForecast(page, after, stale) : null;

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
    const [job] = await Promise.all([
      page.waitForResponse(item => new URL(item.url()).pathname === `/api/v2/jobs/${variant.id}`),
      button(page, 'Relire les calculs').click(),
    ]);
    const rereadProposal = await json(job, 'Calcul initial de la proposition relue');
    assert.equal(rereadProposal.id, variant.id);
    assert.match(variant.input_sha256, revision);
    assert.equal(rereadProposal.input_sha256, variant.input_sha256);
    await page.getByRole('link', { name: `Décision sur ${variant.decisionRunId}`, exact: true }).waitFor();
    const reopened = await exportDossier(page);
    assert.deepEqual(reopened.plan, after.plan);
    assert.deepEqual(reopened.executions[1], variant);

    await load(page, 'Ouvrir un dossier de plan', 'original.json', before);
    await page.getByText('Résultat déclaré dans le dossier').waitFor();
    const [reread] = await Promise.all([
      page.waitForResponse(item => new URL(item.url()).pathname === `/api/v2/jobs/${previous.id}`),
      button(page, 'Relire les calculs').click(),
    ]);
    assert.deepEqual((await json(reread, 'Version initiale archivée')).result.calendar_origin, previous.request.calendar_origin);
    const replayPage = await context.newPage();
    replayPage.setDefaultTimeout(timeout);
    replayPage.on('pageerror', failure => errors.push(failure.message));
    const replayed = await replayProposal(replayPage, headers, identity.protected, variant, proposed, actual);
    assert.deepEqual(errors, []);
    const summaryD08 = { plan_antérieur: previous.request.calendar_origin.source,
      plan_proposé: variant.request.calendar_origin.source, archive: variant.decisionRunId,
      réseau_sha256: actual.network_sha256, rejet_état_périmé: true, rejet_renomination_future: true,
      rejeu_proposition: replayed };
    if (r13) await saveR13(r13, evidence, summaryD08);
    console.log(JSON.stringify(summaryD08, null, 2));
  } catch (failure) {
    console.error(failure);
    console.error((await page.locator('body').innerText()).slice(-4300));
    process.exitCode = 1;
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure); process.exitCode = 1; });
