#!/usr/bin/env node
// Disposable, unprotected API and front, as in B09 and B10.
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const crypto = require('node:crypto');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const front = new URL(process.env.GAZFLOW_FRONT_URL || 'http://127.0.0.1:9000');
const api = new URL((process.env.GAZFLOW_API_URL || 'http://127.0.0.1:3001/api/v2').replace(/\/+$/, '') + '/');
const out = process.env.R03_DIR;
const guided = process.env.GAZFLOW_R03_GUIDED === '1';
const hash = data => crypto.createHash('sha256').update(data).digest('hex');
const file = path.resolve(__dirname, '../docs/science/validation/transient/r03-web/contract.json');
const fixture = `<network xmlns="http://gaslib.zib.de/Gas"><nodes>
<source id="source" geoWGS84Long="2.25" geoWGS84Lat="48.82"><height value="0"/><gasTemperature value="320"/><normDensity value="0.7162"/></source>
<innode id="inlet" geoWGS84Long="2.251" geoWGS84Lat="48.82"><height value="0"/></innode>
<sink id="end" geoWGS84Long="2.27" geoWGS84Lat="48.82"><height value="0"/></sink>
</nodes><connections>
<valve id="gate" from="source" to="inlet"/>
<pipe id="pipe" from="inlet" to="end"><length value="1600"/><diameter value="0.8"/><roughness value="0.00001"/></pipe>
</connections></network>`;
const button = (page, name) => page.getByRole('button', {name, exact:true});
const field = (page, name, value) => page.getByLabel(name, {exact:true}).fill(String(value));
async function choose(page, name, value) {
  await page.locator('.q-select').filter({has:page.getByText(name,{exact:true})}).click();
  await page.getByRole('option',{name:value,exact:true}).click();
}
async function request(response) {
  if (!response.ok()) throw Error(response.status()+' '+await response.text());
  return response.json();
}
async function save(name, value) {
  const data = typeof value === 'string' ? value : JSON.stringify(value);
  await fs.writeFile(path.join(out,name),data,{flag:'wx'});
  console.log('R03-WEB '+JSON.stringify({name,sha256:hash(data)}));
}
async function download(page,name) {
  const [item] = await Promise.all([page.waitForEvent('download'),button(page,name).click()]);
  return fs.readFile(await item.path(),'utf8');
}
async function network(ctx) {
  const {document} = await request(await ctx.request.post(new URL('networks/import',api).href,{
    multipart:{format:'gaslib',atmosphere_pa_abs:'101325',
      net:{name:'R03.net',mimeType:'application/xml',buffer:Buffer.from(fixture)}}}));
  const net = document.network;
  net.nodes.find(n=>n.id==='end').pressure_bounds_pa_abs = {min:2999800};
  const url = new URL('networks/'+encodeURIComponent(document.network_id),api).href;
  return request(await ctx.request.put(url,{data:{base_sha256:document.network_sha256,network:net}}));
}
async function model(page,spec) {
  await page.getByText('Options avancées',{exact:true}).click();
  if (!guided) return field(page,'Modèle et recettes d’injection (JSON)',JSON.stringify(spec));
  await page.getByText('Paramètres physiques et numériques',{exact:true}).click();
  for (const [label, value] of [
    ['Gaz du modèle','Méthane pur (G20)'],['Équation d’état','Gaz parfait'],
    ['Frottement','Nikuradse'],['Intégrateur','TR-BDF2'],['Régime du pas','Pas imposé'],
  ]) await choose(page,label,value);
  for (const [label, value] of [
    ['Température du gaz',spec.closure.temperature_k],['Capacité thermique cp',spec.closure.eos.cp_j_kg_k],
    ['Constante spécifique R',spec.closure.eos.specific_gas_constant_j_kg_k],['Longueur maximale de maille',spec.closure.max_cell_length_m],
    ['Pas minimal',spec.solver_options.step_control.min_seconds],['Pas maximal',spec.solver_options.step_control.max_seconds],
  ]) await field(page,label,value);
  await button(page,'Appliquer les paramètres').click();
}
async function setup(page,id,c,n,dt) {
  await page.goto(new URL('/transient',front).href);
  await page.getByText('Chronologie des manœuvres',{exact:true}).waitFor();
  if (await page.getByRole('combobox',{name:'Réseau',exact:true}).inputValue()!==id) await choose(page,'Réseau',id);
  await field(page,'Pression initiale',30);
  await field(page,'Durée',8);
  await field(page,'Résultats à conserver','');
  await choose(page,'Nœud de soutirage','end');
  await field(page,'Demande de la consigne 1',0);
  await button(page,'Ajouter un profil').click();
  await choose(page,'Nœud de frontière','source');
  await choose(page,'Grandeur imposée','Pression absolue');
  await choose(page,'Interpolation du profil','Rampes linéaires');
  for (const [i,[t,p]] of c.source_pa.entries()) {
    if (i) {
      await button(page,'Ajouter un point').click();
      await field(page,'Instant du point '+(i+1),t);
    }
    await field(page,'Valeur du point '+(i+1),p/1e5);
  }
  await button(page,'Ajouter un déclenchement').click();
  await field(page,'Nom du déclenchement 1','isolate');
  await choose(page,'Objet surveillé','end');
  await field(page,'Tolérance de localisation',dt);
  await choose(page,'Ouvrage · déclenchement 1','gate');
  await model(page,{model_options:{eos:'ideal_gas',friction:'nikuradse',convective_term:false},
    solver_options:{integrator:'tr_bdf2',step_control:{adaptive:false,min_seconds:dt/2,max_seconds:dt,max_step_ratio:2}},
    closure:{temperature_k:320,mole_fractions:{CH4:1},max_cell_length_m:1600/n,
      eos:{model:'ideal_gas',cp_j_kg_k:1750,specific_gas_constant_j_kg_k:500}}});
}
async function run(page,n,name,threshold) {
  const first = name==='close', stem = n+'-'+name;
  await field(page,'Seuil 1',threshold/1e5);
  const [response] = await Promise.all([page.waitForResponse(item=>new URL(item.url()).pathname==='/api/v2/simulate/transient'
    &&item.request().method()==='POST'),button(page,first?'Calculer la journée':'Calculer la variante').click()]);
  const command = response.request().postDataJSON();
  await save(stem+'.request.json',command);
  const ticket = await request(response);
  assert.equal(command.delivery,'stream');
  await button(page,'Résultat JSON').waitFor();
  const live = await request(await page.request.get(new URL('runs/'+ticket.run_id+'/export',api).href));
  await save(stem+'.export.json',live);
  assert.equal(live.result.run_id,ticket.run_id);
  const batch = await request(await page.request.post(new URL('simulate/transient',api).href,{data:{...command,delivery:'batch'}}));
  await save(stem+'.batch.json',batch);
  const errors = [];
  if (first && live.result.events?.length) {
    await button(page,'Voir l’action isolate').click();
  }
  if (live.result.status==='converged') {
    const row = page.getByRole('row').filter({hasText:'Pression sous la borne basse'});
    await row.getByRole('button',{name:/Examiner end à/}).click();
    await page.getByRole('tab',{name:'Table et groupes',exact:true}).click();
    const csv = await download(page,'Exporter la table CSV');
    await save(stem+'.csv',csv);
    await page.getByRole('tab',{name:'Carte temporelle',exact:true}).click();
    await page.getByRole('group',{name:'Carte temporelle du réseau'}).getByRole('button',{name:'Ouvrage pipe',exact:true}).click();
    await page.getByRole('region',{name:'Analyse des résultats transitoires'}).getByText('Ouvrage · pipe',{exact:true}).waitFor();
  } else errors.push(live.result.reason || live.result.status);
  if (first && live.result.accepted_steps?.length) await button(page,'Retenir comme référence').click();
  if (!first && live.result.accepted_steps?.length) {
    const report = await download(page,'Exporter le rapport comparatif');
    await save(n+'-report.json',report);
  }
  return errors;
}
async function main() {
  assert.ok(out,'R03_DIR obligatoire, répertoire réservé à cette campagne');
  await fs.mkdir(out,{recursive:true});
  const raw = await fs.readFile(file);
  assert.equal(hash(raw),'72c850d1e328918086f38453936b688a30879f4d6b931dac914468ecb8a034a4');
  const c = JSON.parse(raw);
  const browser = await chromium.launch();
  const ctx = await browser.newContext({viewport:{width:1440,height:980},acceptDownloads:true});
  const errors = [];
  try {
    const doc = await network(ctx);
    await save('network.json',doc);
    for (const [n,dt] of c.grids) {
      const page = await ctx.newPage();
      page.setDefaultTimeout(Number(process.env.R03_TIMEOUT_MS || 30000));
      page.on('pageerror',err=>errors.push(err.message));
      try {
        await setup(page,doc.network_id,c,n,dt);
        errors.push(...await run(page,n,'close',c.close_below_pa));
        errors.push(...await run(page,n,'open',c.unreachable_below_pa));
      } catch (e) {
        errors.push([n,String(e)]);
        console.error(e,(await page.locator('body').innerText()).slice(-1800));
      } finally { await page.close(); }
    }
    await save('session.json',{errors,contract:hash(raw),browser:browser.version(),guided});
    assert.deepEqual(errors,[]);
  } finally { await browser.close(); }
}
main().catch(e=>{ console.error(e); process.exitCode=1; });
