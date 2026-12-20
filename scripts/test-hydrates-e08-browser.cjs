#!/usr/bin/env node
const assert = require('node:assert/strict');
const { readFile } = require('node:fs/promises');
const { join } = require('node:path');

const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const reportPath = process.env.GAZFLOW_HYDRATES_PROFILE ||
  join(__dirname, '../docs/science/validation/hydrates-e08/profil.json');
const token = process.env.GAZFLOW_HYDRATES_TOKEN;

async function main() {
  assert.ok(['http:', 'https:'].includes(front.protocol) && ['127.0.0.1', 'localhost', '[::1]'].includes(front.hostname),
    'Instance locale de recette requise.');
  const bytes = await readFile(reportPath);
  const report = JSON.parse(bytes);
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ acceptDownloads: true, locale: 'fr-FR', viewport: { width: 1440, height: 900 } });
    const errors = [], writes = [];
    page.on('pageerror', failure => errors.push(failure.message));
    page.on('request', request => {
      const { pathname } = new URL(request.url());
      if (pathname.startsWith('/api/v2/') && !['GET', 'HEAD'].includes(request.method())) writes.push(pathname);
    });
    await page.goto(new URL('/exports', front).href);
    if (token) {
      await page.getByLabel('Jeton personnel').fill(token);
      await page.getByRole('button', { name: 'Ouvrir les études', exact: true }).click();
    }
    const heading = page.getByRole('heading', { name: 'Eau libre et hydrates · R23', exact: true });
    const profile = page.getByRole('region', { name: 'Profil des tronçons R23' });
    const file = page.locator('.q-file').filter({ hasText: 'Lire un fichier JSON GazFlow' }).locator('input[type="file"]');
    const open = (buffer, name = 'profil.json') => file.setInputFiles({ name, mimeType: 'application/json', buffer });
    const list = profile.getByRole('list', { name: 'Tronçons affichés' });

    await open(bytes);
    await heading.waitFor();
    await page.waitForFunction(() => document.activeElement?.textContent?.trim() === 'Eau libre et hydrates · R23');
    await profile.getByRole('heading', { name: report.study, exact: true }).waitFor();
    assert.equal(await profile.locator('time').getAttribute('datetime'), report.time_utc);
    assert.equal(await list.getByRole('listitem').count(), 6);
    for (const phrase of ['Hydrates possibles', 'Au-dessus de la frontière des hydrates',
      'La plage de température recouvre la frontière des hydrates.', 'Mesures de référence en désaccord à cette pression.',
      'Point de rosée sur eau liquide manquant.', 'Pression et température locales indisponibles.']) {
      await list.getByText(phrase, { exact: true }).first().waitFor();
    }
    const counts = profile.getByRole('definition').filter({ hasText: /^(1|4)$/ });
    assert.deepEqual(await counts.allTextContents(), ['1', '4', '1']);
    assert.equal(await page.getByRole('button', { name: 'Approuver cette version' }).count(), 0);
    await profile.getByText('Provenance déclarée', { exact: true }).click();
    await profile.getByText(report.input_sha256, { exact: true }).waitFor();
    const [download] = await Promise.all([
      page.waitForEvent('download'), page.getByRole('button', { name: 'Enregistrer le fichier original' }).click(),
    ]);
    assert.deepEqual(await readFile(await download.path()), bytes);

    await page.setViewportSize({ width: 390, height: 844 });
    const fits = () => page.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth);
    await fits();
    const filter = profile.getByRole('combobox', { name: 'État des hydrates', exact: true });
    await filter.focus();
    await page.keyboard.press('End');
    await list.getByText('Au-dessus de la frontière des hydrates', { exact: true }).waitFor();
    assert.equal(await list.getByRole('listitem').count(), 1);
    await filter.selectOption('indeterminate');
    assert.equal(await list.getByRole('listitem').count(), 4);
    await fits();

    const multi = { ...report, pipes: Array.from({ length: 3 }, (_, i) => ({ ...report.pipes[0], id: `P${i + 1}` })) };
    await open(Buffer.from(JSON.stringify(multi)), 'profil-pagine.json');
    await profile.getByText('Page 1 sur 2', { exact: true }).waitFor();
    assert.equal(await list.getByRole('listitem').count(), 12);
    await profile.getByRole('button', { name: 'Suivante', exact: true }).click();
    await profile.getByText('Page 2 sur 2', { exact: true }).waitFor();
    assert.equal(await list.getByRole('listitem').count(), 6);
    await profile.getByRole('combobox', { name: 'Conduite', exact: true }).selectOption('P1');
    assert.equal(await list.getByRole('listitem').count(), 6);
    assert.equal(await list.getByRole('heading', { name: /^P2|^P3/ }).count(), 0);

    const invalid = structuredClone(report);
    invalid.pipes[0].segments[1].from_m += 1;
    await open(Buffer.from(JSON.stringify(invalid)), 'profil-incomplet.json');
    await page.getByRole('alert').filter({ hasText: /Profil R23 incohérent.*Bornes invalides/ }).waitFor();
    assert.equal(await profile.count(), 0);
    assert.deepEqual(errors, []);
    assert.deepEqual(writes, []);
    console.log('Profil R23 lu et filtré, original préservé, couverture invalide refusée localement.');
  } finally { await browser.close(); }
}

main().catch(failure => { console.error(failure.message); process.exitCode = 1; });
