#!/usr/bin/env node
// Real ZIP replays on a disposable, initially empty GazFlow instance.
const assert = require('node:assert/strict');
const { createHash } = require('node:crypto');
const { mkdir, readFile, writeFile } = require('node:fs/promises');
const { join } = require('node:path');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const token = process.env.GAZFLOW_PASSATION40_TOKEN;
const node = 'sink_12';
const revision = '21bbca5c4da58dc920ce2e00a051ce7deef2d1fd1bafa348f884652a6674ad66';
const formatter = new Intl.NumberFormat('fr-FR', { maximumFractionDigits: 3 });
const display = value => String(value).replace(/\s+/gu, ' ').trim();
const number = value => display(formatter.format(value));
const digest = bytes => createHash('sha256').update(bytes).digest('hex');
const button = (page, name) => page.getByRole('button', { name, exact: true });
const proofDir = process.env.GAZFLOW_PASSATION40_EVIDENCE;

function elapsed(seconds) {
  if (seconds < 3600) return number(seconds) + ' s';
  const hour = Math.floor(seconds / 3600);
  const minute = String(Math.floor((seconds % 3600) / 60)).padStart(2, '0');
  const remainder = seconds % 60;
  return hour + ' h ' + minute + ' min' + (remainder ? ' ' + number(remainder) + ' s' : '');
}

function pressureDifference(reference, variant) {
  const pressures = run => new Map(run.accepted_steps.flatMap(step => {
    const pressure = step.pressure_pa_abs[node];
    return Number.isFinite(pressure) ? [[step.time_s, pressure]] : [];
  }));
  const a = pressures(reference);
  const b = pressures(variant);
  const times = [...a.keys()].filter(time => b.has(time)).sort((x, y) => x - y);
  assert.ok(times.length, 'Aucun instant de pression commun à ' + node);
  const differences = times.map(time => ({
    time_s: time,
    reference_pa_abs: a.get(time),
    variant_pa_abs: b.get(time),
    variant_minus_reference_pa: b.get(time) - a.get(time),
    absolute_difference_pa: Math.abs(b.get(time) - a.get(time)),
  }));
  // Earliest instant wins if several magnitudes are equal.
  const maximum = differences.reduce((a, b) => b.absolute_difference_pa > a.absolute_difference_pa ? b : a);
  assert.ok(maximum.absolute_difference_pa > 0, 'Les deux profils de pression sont identiques.');
  return { node_id: node, common_instant_count: times.length, maximum_difference: maximum };
}

function checkReplayed(run) {
  assert.match(run.run_id, /^transient-/);
  assert.equal(run.model_stamp.network_sha256, revision);
  assert.equal(run.units.pressure, 'Pa');
  assert.equal(run.units.pressure_basis, 'absolute');
  assert.equal(run.status, 'converged');
  assert.equal(run.last_accepted_time_s, 86400);
  assert.equal(run.summary.requested_end_s, 86400);
  assert.ok(run.accepted_steps.length > 0);
  assert.equal(run.accepted_steps.at(-1).time_s, 86400);
}

function panel(page, title) {
  return page.locator('.summary-panel').filter({ has: page.getByRole('heading', { name: title, exact: true }) });
}

async function checkMinimum(page, run) {
  const { min, coverage } = run.summary.accepted.node_pressure_pa_abs;
  const total = coverage.complete + coverage.partial + coverage.missing;
  const expected = coverage.complete === total && total > 0
    ? 'Complète · ' + total + '/' + total
    : 'Partielle · ' + coverage.complete + '/' + total + ' complets, ' + coverage.partial + ' partiel' + (coverage.partial > 1 ? 's' : '');
  const row = panel(page, 'Variante').getByRole('row').filter({
    has: page.getByRole('rowheader', { name: /^Pression nodale/ }),
  });
  assert.equal(display(await row.getByRole('rowheader').innerText()), 'Pression nodale ' + expected);
  const minimum = row.getByRole('cell').first();
  assert.ok(display(await minimum.innerText()).includes(number(min.value) + ' Pa abs'));
  await minimum.getByText('Nœud ' + min.location.node, { exact: true }).waitFor();
  const published = run.accepted_steps.find(step => step.time_s === min.time_s);
  const publishedPressure = published?.pressure_pa_abs[min.location.node];
  if (Number.isFinite(publishedPressure)) assert.equal(publishedPressure, min.value);
  const instant = minimum.locator('[title]').filter({ hasText: elapsed(min.time_s) });
  assert.equal(display(await instant.getAttribute('title')), 't = ' + number(min.time_s) + ' s');
  assert.equal(display(await instant.innerText()), elapsed(min.time_s) + (published ? '' : ' · hors sorties publiées'));
  return {
    minimum: min, coverage,
    instant_published: !!published,
    on_selected_curve: min.location.node === node && Number.isFinite(publishedPressure),
  };
}

function checkReportSide(side, run) {
  assert.equal(side.run_id, run.run_id);
  assert.equal(side.network_sha256, revision);
  assert.deepEqual(side.model_stamp, run.model_stamp);
  assert.deepEqual(side.calendar_origin, run.calendar_origin);
  assert.equal(side.status, run.status);
  assert.equal(side.requested_end_s, run.summary.requested_end_s);
  assert.equal(side.last_accepted_time_s, run.last_accepted_time_s);
  assert.equal(side.published_step_count, run.accepted_steps.length);
  assert.deepEqual(side.summary, run.summary);
}

async function saveEvidence(page, studies, initial, final, reopened, profile, report) {
  async function fetch(id, part, mime) {
    const response = await page.request.get(new URL(`/api/v2/runs/${id}/${part}`, front).href, {
      maxRedirects: 0, headers: { Accept: mime, ...(token ? { Authorization: 'Bearer ' + token } : {}) },
    });
    assert.equal(response.status(), 200, `Pièce ${part} indisponible sur ${id}`);
    assert.equal(response.headers()['content-type']?.split(';')[0], mime);
    return response.body();
  }
  await mkdir(proofDir, { mode: 0o700 });
  const write = (name, bytes) => writeFile(join(proofDir, name), bytes, { flag: 'wx', mode: 0o600 });
  const entries = {};
  for (const [name, run, source] of studies) {
    const archive = await fetch(run.run_id, 'study', 'application/zip');
    const result = await fetch(run.run_id, 'export', 'application/json');
    const exported = JSON.parse(result);
    assert.match(exported.network_id, /^replay-network-[a-f0-9]{32}$/);
    assert.deepEqual(exported.result, run);
    await write(`${name}.zip`, archive);
    await write(`${name}.json`, result);
    entries[name] = { run_id: run.run_id, source_zip_sha256: digest(source),
      replay_zip_sha256: digest(archive), replay_export_sha256: digest(result) };
  }
  await write('comparatif.json', report);
  await write('reprise.json', JSON.stringify({ schema_version: 'gazflow-passation40-cold/v1',
    initial_run_ids: initial.map(run => run.run_id), final_run_ids: final.map(run => run.run_id),
    reopened_run_id: reopened, network_sha256: revision, profile_sha256: digest(profile),
    comparison_sha256: digest(report), studies: entries }, null, 2));
}

async function main() {
  assert.ok(
    ['http:', 'https:'].includes(front.protocol) && ['127.0.0.1', 'localhost', '[::1]'].includes(front.hostname),
    'Banc local jetable requis.',
  );
  const paths = ['GAZFLOW_PASSATION40_NOMINAL_ZIP', 'GAZFLOW_PASSATION40_PEAK_ZIP', 'GAZFLOW_PASSATION40_B14'];
  for (const key of paths) assert.ok(process.env[key], key + ' requis.');
  const [nominalZip, peakZip, profile] = await Promise.all(paths.map(key => readFile(process.env[key])));
  assert.notEqual(digest(nominalZip), digest(peakZip), 'Les deux ZIP sont identiques.');
  const outagePath = process.env.GAZFLOW_PASSATION40_OUTAGE_ZIP;
  assert.equal(Boolean(proofDir), Boolean(outagePath), 'Renseigner ensemble GAZFLOW_PASSATION40_EVIDENCE et GAZFLOW_PASSATION40_OUTAGE_ZIP.');
  const outageZip = outagePath && await readFile(outagePath);
  if (outageZip) assert.equal(new Set([nominalZip, peakZip, outageZip].map(digest)).size, 3);
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ acceptDownloads: true, locale: 'fr-FR' });
    page.setDefaultTimeout(Number(process.env.GAZFLOW_PASSATION40_TIMEOUT_MS || 180000));
    const errors = [];
    page.on('pageerror', failure => errors.push(failure.name));
    const authenticate = async () => {
      if (token) {
        await page.getByLabel('Jeton personnel').fill(token);
        await button(page, 'Ouvrir les études').click();
      }
      await page.getByRole('heading', { name: 'Étude transitoire', exact: true }).waitFor();
    };
    const listRuns = async () => {
      const response = await page.request.get(new URL('/api/v2/runs', front).href, {
        maxRedirects: 0, headers: token ? { Authorization: 'Bearer ' + token } : {},
      });
      assert.equal(response.status(), 200, 'Le catalogue des exécutions doit être lisible.');
      return response.json();
    };
    await page.goto(new URL('/transient', front).href);
    await authenticate();
    const initialRuns = await listRuns();
    assert.deepEqual(initialRuns, [], 'Le serveur cible contient déjà des exécutions.');
    const zip = page.locator('input[accept*=".zip"]');
    const attachment = page.locator('.q-file').filter({
      has: page.getByText('Fichier de consignes .b14 du dossier', { exact: true }),
    }).locator('input[type=file]:enabled');

    async function replay(bytes, label, first) {
      await zip.setInputFiles({ name: label + '.zip', mimeType: 'application/zip', buffer: bytes });
      const [response] = await Promise.all([
        page.waitForResponse(item => item.url() === new URL('/api/v2/studies/replay', front).href
          && item.request().method() === 'POST'),
        button(page, 'Rejouer le ZIP').click(),
      ]);
      assert.ok(response.ok(), 'Rejeu refusé pour ' + label + ' · HTTP ' + response.status());
      const run = await response.json();
      checkReplayed(run);
      await page.waitForURL(url => url.searchParams.get('run') === run.run_id);
      if (first) {
        await attachment.setInputFiles({ name: 'journees.b14', mimeType: 'application/octet-stream', buffer: profile });
      }
      const banner = page.locator('section.results .demo-banner[data-run="' + run.run_id + '"]');
      await banner.getByText(new RegExp('^B14(?:-BIS)? · ' + label + '$')).waitFor();
      await banner.getByText(digest(profile), { exact: true }).waitFor();
      const stock = await banner.getByText(/Stock final de/).innerText();
      assert.equal(display(stock), 'Stock final de ' + number(run.accepted_steps.at(-1).linepack_kg) + ' kg.');
      assert.equal(new URL(page.url()).searchParams.get('run'), run.run_id);
      return run;
    }

    const reference = await replay(nominalZip, 'Nominal', true);
    await button(page, 'Retenir comme référence').click();
    const variant = await replay(peakZip, 'Pointe', false);
    assert.notEqual(reference.run_id, variant.run_id);
    assert.notEqual(reference.model_stamp.boundaries_sha256, variant.model_stamp.boundaries_sha256);
    await panel(page, 'Référence').getByText(reference.run_id, { exact: false }).waitFor();
    await panel(page, 'Variante').getByText(variant.run_id, { exact: false }).waitFor();

    const comparison = pressureDifference(reference, variant);
    const maximum = comparison.maximum_difference;
    const selector = page.locator('.q-select').filter({ has: page.getByText('Nœud observé', { exact: true }) });
    await selector.click();
    await page.getByRole('option', { name: node, exact: true }).click();
    await selector.getByText(node, { exact: true }).waitFor();
    await page.getByRole('img', { name: 'Pressions publiées des deux variantes sur le même axe de temps' }).waitFor();
    const indication = await page.locator('.chart-values + p').innerText();
    const prefix = 'Écart maximal en valeur absolue de ' + number(maximum.absolute_difference_pa)
      + ' Pa à ' + elapsed(maximum.time_s);
    assert.ok(display(indication).startsWith(prefix), 'Écart maximal et instant : ' + display(indication));
    assert.ok(display(indication).endsWith(comparison.common_instant_count + ' instants comparables.'));
    const cursor = await page.locator('.chart-values dd').allTextContents();
    assert.deepEqual(cursor.map(display), [
      elapsed(maximum.time_s), number(maximum.reference_pa_abs) + ' Pa abs',
      number(maximum.variant_pa_abs) + ' Pa abs', number(maximum.variant_minus_reference_pa) + ' Pa',
    ]);
    const minimum = await checkMinimum(page, variant);

    const [download] = await Promise.all([
      page.waitForEvent('download'), button(page, 'Exporter le rapport comparatif').click(),
    ]);
    const bytes = await readFile(await download.path());
    const report = JSON.parse(bytes);
    checkReportSide(report.reference, reference);
    checkReportSide(report.variant, variant);
    const includesPressureComparison = Object.hasOwn(report, 'pressure_comparison');
    if (includesPressureComparison) {
      assert.deepEqual(report.pressure_comparison, comparison);
      if (maximum.time_s >= 3600) assert.ok(display(indication).includes('(' + number(maximum.time_s) + ' s écoulées)'));
    } else {
      assert.ok(!proofDir && process.env.GAZFLOW_PASSATION40_ALLOW_SUMMARY_ONLY === '1',
        'Le rapport exporté ne conserve ni le nœud sélectionné, ni son écart maximal, ni sa couverture comparée.');
    }

    const studies = [['nominal', reference, nominalZip], ['pointe', variant, peakZip]];
    if (outageZip) studies.push(['indisponibilite', await replay(outageZip, 'Indisponibilité', false), outageZip]);
    const lastRun = studies.at(-1)[1].run_id;
    await page.reload();
    await authenticate();
    await panel(page, 'Résultat du calcul').getByText(lastRun, { exact: false }).waitFor();
    const finalRuns = await listRuns();
    const ids = studies.map(([, run]) => run.run_id);
    assert.equal(new Set(ids).size, ids.length);
    assert.deepEqual(finalRuns.map(run => run.run_id).sort(), ids.sort());
    assert.deepEqual(errors, []);
    if (proofDir) await saveEvidence(page, studies, initialRuns, finalRuns, lastRun, profile, bytes);
    console.log(JSON.stringify({
      reference: reference.run_id, variant: variant.run_id, network_sha256: revision,
      zip_sha256: { nominal: digest(nominalZip), pointe: digest(peakZip) },
      profile_sha256: digest(profile), pressure_comparison: comparison, peak_nodal_minimum: minimum,
      comparison_export_sha256: digest(bytes), export_includes_pressure_comparison: includesPressureComparison,
    }));
  } finally {
    await browser.close();
  }
}

main().catch(failure => { console.error(failure.message); process.exitCode = 1; });
