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

// The pinned network has the same absolute bounds at its 40 nodes.
// Recompute the extrema from all published values, independently of the summary.
async function checkLimits(page, run, title = 'Résultat du calcul') {
  const limits = run.summary.node_pressure_limits;
  const steps = run.accepted_steps;
  assert.equal(steps.length, 288);
  assert.equal(run.summary.accepted_steps, steps.length);
  assert.equal(limits.node_count, 40);
  assert.equal(limits.bounded_nodes, 40);
  assert.deepEqual(limits.coverage, { complete: 288, partial: 0, missing: 0 });
  let worst = Infinity;
  let violations = 0;
  let first;
  for (const [index, step] of steps.entries()) {
    assert.equal(step.time_s, 300 * (index + 1));
    const pressures = Object.values(step.pressure_pa_abs);
    assert.equal(pressures.length, 40);
    assert.ok(pressures.every(Number.isFinite));
    const margin = Math.min(Math.min(...pressures) - 101325, 8101325 - Math.max(...pressures));
    if (margin < 0) {
      violations++;
      first ??= step.time_s;
    }
    worst = Math.min(margin, worst);
  }
  assert.equal(limits.violated_steps, violations);
  assert.equal(limits.first_violation?.time_s, first);
  const m = limits.minimum;
  assert.equal(m.pressure_pa_abs, steps[m.time_s / 300 - 1].pressure_pa_abs[m.node]);
  assert.ok(Math.abs(m.margin_pa - worst) < 1e-6);
  assert.ok(Math.abs(Math.min(m.pressure_pa_abs - 101325, 8101325 - m.pressure_pa_abs) - worst) < 1e-6);
  const block = panel(page, title).getByTestId('accepted-limits');
  const content = display(await block.innerText());
  assert.ok(content.includes('Complète · 288/288') && content.includes('40 sur 40'), content);
  assert.ok(content.includes('au nœud ' + m.node + ' à ' + elapsed(m.time_s)), content);
  assert.equal(content.includes('Premier dépassement'), violations > 0);
  const daily = panel(page, title).getByTestId('daily-inventory');
  const end = steps.at(-1).linepack_kg;
  const start = run.summary.initial.linepack_kg.min.value;
  assert.equal(display(await daily.locator('tbody tr').innerText()),
    ['24 h', number(end), number(end - start), 'Indisponible'].join(' '));
}

async function checkFailures(page, zip, listRuns, ids) {
  const tampered = process.env.GAZFLOW_PASSATION40_TAMPERED;
  const partial = process.env.GAZFLOW_PASSATION40_PARTIAL;
  if (!tampered && !partial) return;
  assert.ok(tampered && partial && proofDir, 'Fournir le contrôle ZIP, le résultat partiel et le dossier de preuve.');
  const unchanged = async () => {
    assert.ok(!new URL(page.url()).searchParams.has('run'));
    assert.deepEqual((await listRuns()).map(run => run.run_id).sort(), ids);
  };
  await zip.setInputFiles(tampered);
  const [response] = await Promise.all([
    page.waitForResponse(item => item.url() === new URL('/api/v2/studies/replay', front).href
      && item.request().method() === 'POST'),
    button(page, 'Rejouer le ZIP').click(),
  ]);
  assert.equal(response.status(), 400);
  await page.getByRole('alert').filter({ hasText: /intégrité|invalide|empreinte|archive|manifest|hash|sha256/i }).first().waitFor();
  assert.equal(await panel(page, 'Résultat du calcul').count(), 0);
  await unchanged();
  const run = JSON.parse(await readFile(partial)).result;
  assert.equal(run.status, 'ill_posed');
  assert.equal(run.last_accepted_time_s, 60);
  assert.equal(run.summary.requested_end_s, 60.001);
  await zip.setInputFiles(partial);
  await button(page, 'Lire les résultats').click();
  const result = panel(page, 'Résultat du calcul');
  await result.getByText('Interrompue · problème mal posé', { exact: true }).waitFor();
  const content = display(await result.innerText());
  assert.ok(content.includes('Dernier pas accepté à 60 s sur 60,001 s demandées'), content);
  assert.ok(content.includes('Premier dépassement observé à 30 s au nœud entry01'), content);
  await unchanged();
  const cycle = process.env.GAZFLOW_PASSATION40_CYCLE;
  if (cycle) {
    const data = JSON.parse(await readFile(cycle)).result;
    const ends = [86400, 172800].map(t => data.accepted_steps.find(s => s.time_s === t));
    assert.equal(data.last_accepted_time_s, 172800);
    assert.ok(ends.every(Boolean));
    const [day1, day2] = ends;
    const start = data.summary.initial.linepack_kg.min.value;
    const drift = day2.linepack_kg - day1.linepack_kg;
    const drop = day2.pressure_pa_abs.sink_95 - day1.pressure_pa_abs.sink_95;
    assert.ok(Math.abs(day1.linepack_kg - start) < 1 && drift < -345000 && drop < -123000);
    await zip.setInputFiles(cycle);
    await button(page, 'Lire les résultats').click();
    const table = result.getByTestId('daily-inventory');
    await table.getByText('48 h', { exact: true }).waitFor();
    assert.deepEqual((await table.locator('tbody tr').allInnerTexts()).map(display), [
      ['24 h', number(day1.linepack_kg), number(day1.linepack_kg - start), 'Indisponible'].join(' '),
      ['48 h', number(day2.linepack_kg), number(drift), number(drop), '· sink_95'].join(' '),
    ]);
    await unchanged();
    await table.screenshot({ path: join(proofDir, 'stock-48h.png') });
  }
  const week = process.env.GAZFLOW_PASSATION40_WEEK;
  if (week) {
    const data = JSON.parse(await readFile(week)).result;
    assert.equal(data.last_accepted_time_s, 604800);
    assert.equal(data.accepted_steps.length, 1092);
    await zip.setInputFiles(week);
    await button(page, 'Lire les résultats').click();
    const table = result.getByTestId('daily-inventory');
    await table.getByText('168 h', { exact: true }).waitFor();
    assert.equal(await table.locator('tbody tr').count(), 7);
    let previous = data.summary.initial.linepack_kg.min.value;
    for (let i = 1; i <= 7; i++) {
      const row = table.locator('tbody tr').nth(i - 1);
      const current = data.accepted_steps.find(s => s.time_s === i * 86400).linepack_kg;
      const cells = (await row.locator('td').allInnerTexts()).map(display);
      assert.deepEqual(cells.slice(0, 2), [number(current), number(current - previous)]);
      assert.equal(cells[2] === 'Indisponible', i === 1);
      previous = current;
    }
    await unchanged();
    await table.screenshot({ path: join(proofDir, 'stock-168h.png') });
  }
  const fortnight = process.env.GAZFLOW_PASSATION40_FORTNIGHT;
  if (fortnight) {
    await zip.setInputFiles(fortnight);
    await button(page, 'Lire les résultats').click();
    const table = result.getByTestId('daily-inventory');
    await table.getByText('336 h', { exact: true }).waitFor();
    const field = table.getByLabel('Tolérance de stock (± kg)');
    await field.fill('2619');
    await table.getByText('1 hors bande sur 14 clôtures vérifiables.', { exact: true }).waitFor();
    await table.getByText('Premier écart observé à J8.', { exact: true }).waitFor();
    await table.getByText('De nouveau dans la bande à J9.', { exact: true }).waitFor();
    const rows = table.locator('tbody tr');
    assert.equal(await rows.count(),7);
    assert.ok(display(await rows.first().innerText()).includes('Hors bande'));
    assert.equal(await table.getByText('Hors bande', { exact: true }).count(),1);
    await table.screenshot({path:join(proofDir,'stock-336h.png')});
    await button(table,'Jours précédents').click();
    await table.getByText('24 h', {exact:true}).waitFor();
    assert.equal(await table.getByText('Hors bande',{exact:true}).count(),0);
    await table.getByText('Premier écart observé à J8.', {exact:true}).waitFor();
    await button(table,'Jours suivants').click();
    await table.getByText('336 h', {exact:true}).waitFor();
    await field.fill('30000,0');
    await table.getByText('0 hors bande sur 14 clôtures vérifiables.', {exact:true}).waitFor();
    await unchanged();
  }
  const shift = process.env.GAZFLOW_PASSATION40_SHIFT;
  if (shift) {
    const prefix = process.env.GAZFLOW_PASSATION40_SHIFT_PREFIX;
    assert.ok(prefix);
    const calls = [];
    const capture = request => {
      if (request.method() === 'POST' && request.url().endsWith('/exports/read')) calls.push(request.url());
    };
    page.on('request', capture);
    const view = page.getByTestId('shift-review');
    for (const [file, count] of [[prefix, 12], [shift, 30]]) {
      await zip.setInputFiles(file);
      await button(page, 'Lire les résultats').click();
      await view.getByText(count + ' / ' + count, { exact: true }).waitFor();
      assert.equal(await view.locator('tbody tr').count(), count);
      assert.equal(await panel(page, 'Résultat du calcul').count(), 0);
      assert.equal(await view.getByRole('status').count(), count === 12 ? 1 : 0);
      assert.ok(display(await view.locator('tbody tr').nth(11).innerText()).includes('7 s'));
      await unchanged();
    }
    await view.screenshot({path:join(proofDir,'surveillance.png')});
    await view.getByRole('checkbox').click();
    assert.ok(await view.locator('tbody tr').count() < 30);
    assert.ok(await view.locator('tbody tr').count() > 0);
    const registers = process.env.GAZFLOW_PASSATION40_REGISTERS;
    if (registers) {
      await view.getByRole('checkbox').click();
      for (const [file, minute, message] of [
        ['0-late-registers', 4, 'Index inexploitable'],
        ['0-multiple-registers', 15, 'Contradiction avec le débit'],
      ]) {
        await zip.setInputFiles(join(registers, file + '.result.json'));
        await button(page, 'Lire les résultats').click();
        await view.getByText('20 / 20', { exact: true }).waitFor();
        const row = view.locator('tbody tr').nth(minute);
        await row.getByText(message, { exact: false }).first().waitFor();
        assert.equal(await view.locator('tbody tr').count(), 20);
        assert.ok((await row.innerText()).includes('Indéterminé'));
        assert.equal(await row.locator('li').count(), minute === 4 ? 2 : 1);
        for (const point of ['Entrée', 'Point intermédiaire', 'Sortie']) {
          assert.ok((await row.innerText()).includes(point));
        }
        assert.ok((await view.getByTestId('shift-registers').locator('summary').innerText())
          .includes((minute === 4 ? 4 : 3) + ' min à examiner sur 20'));
        const coverage = view.getByTestId('shift-coverage');
        assert.ok(display(await coverage.innerText()).includes((minute === 4 ? 6 : 4) + ' min sur 19'));
        if (minute === 4) {
          await coverage.locator('summary').click();
          assert.equal(await coverage.locator('.window').count(), 4);
          assert.ok(display(await coverage.innerText()).includes('00:04:00 à 1970-01-02 00:06:00'));
          assert.ok(display(await coverage.innerText()).includes('00:10:00 à 1970-01-02 00:12:00'));
          assert.ok(display(await row.innerText()).includes('Bilan indisponible'));
          await coverage.screenshot({path:join(proofDir,'disponibilite-bilans.png')});
          await coverage.locator('summary').click();
        }
        await unchanged();
      }
      await view.getByRole('checkbox').click();
      const incidents = view.locator('tbody tr').filter({ hasText: 'Contradiction avec le débit' });
      assert.equal(await incidents.count(), 3);
      await incidents.first().evaluate(row => {
        const container = row.closest('.scroller');
        container.scrollTop = row.offsetTop - container.querySelector('thead').offsetHeight;
      });
      await view.screenshot({path:join(proofDir,'index-compteurs.png')});
    }
    page.off('request', capture);
    assert.deepEqual(calls, []);
  }
  return { registers_checked: Boolean(process.env.GAZFLOW_PASSATION40_REGISTERS && shift), shift_checked: Boolean(shift), fortnight_checked: Boolean(fortnight), week_checked: Boolean(week), cycle_checked: Boolean(cycle), tampered_http: response.status(), partial_status: run.status, last_s: 60, requested_s: 60.001,
    tampered_sha256: digest(await readFile(tampered)), partial_sha256: digest(await readFile(partial)) };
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

    const measurements = {};
    async function replay(bytes, label, first) {
      await zip.setInputFiles({ name: label + '.zip', mimeType: 'application/zip', buffer: bytes });
      const start = performance.now();
      const [response] = await Promise.all([
        page.waitForResponse(item => item.url() === new URL('/api/v2/studies/replay', front).href
          && item.request().method() === 'POST'),
        button(page, 'Rejouer le ZIP').click(),
      ]);
      assert.ok(response.ok(), 'Rejeu refusé pour ' + label + ' · HTTP ' + response.status());
      const run = await response.json();
      const replayMs = Math.round(performance.now() - start);
      checkReplayed(run);
      measurements[label] = { replay_ms: replayMs, bounds: run.summary.node_pressure_limits };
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
      await checkLimits(page, run, first ? 'Résultat du calcul' : 'Variante');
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
    await checkLimits(page, studies.at(-1)[1]);
    const finalRuns = await listRuns();
    const ids = studies.map(([, run]) => run.run_id);
    assert.equal(new Set(ids).size, ids.length);
    assert.deepEqual(finalRuns.map(run => run.run_id).sort(), ids.sort());
    assert.deepEqual(errors, []);
    if (proofDir) await saveEvidence(page, studies, initialRuns, finalRuns, lastRun, profile, bytes);
    const failures = await checkFailures(page, zip, listRuns, ids);
    assert.deepEqual(errors, []);
    console.log(JSON.stringify({
      measurements, failures,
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
