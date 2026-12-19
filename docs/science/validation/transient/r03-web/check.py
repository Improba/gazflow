"""Contrôle du témoin R03 depuis les fichiers publiés par B09 et B10."""
import argparse
import csv
from hashlib import sha256
import json
import math
from pathlib import Path
from reference import C,H,L,P,Q,M0,T,LABELS,LIMITS,SHA,TRAVEL,acoustic,crossing,ramp,references


def need(ok,reason):
    if not ok:
        raise ValueError(reason)


def number(x):
    need(type(x) in (float,int) and math.isfinite(x),'nombre manquant ou non fini')
    return x


def load(path):
    return json.loads(path.read_bytes(),parse_constant=lambda x: number(None))


def network(doc):
    nodes=doc['network']['nodes']
    edges=doc['network']['edges']
    need(len(nodes)==3 and {r['id']:r['kind'] for r in nodes}==
         {'source':'entry','inlet':'interior','end':'exit'} and all(r['elevation_m']==0 for r in nodes),
         'nœuds ou dénivelée')
    end=next(n for n in nodes if n['id']=='end')
    need(end['pressure_bounds_pa_abs']['min']==C['minimum_pa'],'borne aval')
    need(len(edges)==2 and {e['id']:(e['kind'],e['from'],e['to']) for e in edges}==
         {'gate':('valve','source','inlet'),'pipe':('pipe','inlet','end')},'topologie')
    pipe=next(e for e in edges if e['id']=='pipe')
    need(all(pipe[k]==C[k] for k in ('length_m','diameter_m','roughness_m')),'dimensions')
    need(len(doc['network_sha256'])==64,'empreinte réseau')


def request(req,doc,n,dt,close):
    need(req['network_id']==doc['network_id'] and req['duration_s']==H and
         req['delivery']=='stream' and req.get('output_mode','all_steps')=='all_steps'
         and not req.get('output_times_s') and not req.get('events'),'requête ou calendrier')
    need(req['initial']=={'method':'steady','conditions':{
        'pressure_pa_abs':{'source':P},'mass_injection_kg_s':{'end':0}}},'départ')
    need(req['boundary_profiles']=={
        'pressure_pa_abs':{'source':{'interpolation':'linear','points':[
            {'time_s':t,'value':p/1e5*1e5} for t,p in C['source_pa']]}},
        'mass_injection_kg_s':{'end':{'interpolation':'step','points':[{'time_s':0,'value':0}]}}},
        'profil de frontière')
    threshold=C['close_below_pa' if close else 'unreachable_below_pa']/1e5*1e5
    need(req['conditional_events']==[dict(id='isolate',direction='below',threshold=threshold,
        quantity=dict(kind='node_pressure',node_id='end'),action=dict(kind='close',element_id='gate'),
        time_tolerance_s=dt,delay_s=0)],'événement')
    closure=req['closure']
    need(closure['mole_fractions']=={'CH4':1} and closure['temperature_k']==C['temperature_k']
         and closure['max_cell_length_m']==L/n
         and closure['eos']==dict(model='ideal_gas',cp_j_kg_k=C['cp_j_kg_k'],
         specific_gas_constant_j_kg_k=C['specific_gas_constant_j_kg_k']),'fermeture thermodynamique')
    return threshold


def model(r,doc,n,dt):
    stamp=r['model_stamp']
    m=stamp['model_options']
    s=stamp['solver_options']
    c=s['step_control']
    need(stamp['network_sha256']==doc['network_sha256'] and stamp['eos_evaluation']=='direct'
         and m['eos']=='ideal_gas' and m['friction']=='nikuradse' and not any(
             m[k] for k in ('convective_term','quality','thermal')),'modèle')
    need(s['integrator']=='tr_bdf2' and (s['relative_tolerance'],s['continuity_tolerance'])==(1e-8,1e-12)
         and c['adaptive'] is False and c['max_seconds']==dt and c['min_seconds']==dt/2
         and c['max_step_ratio']==2 and r['mesh']==dict(max_cell_length_m=L/n,source='declared'),
         'intégration ou maillage')


def equilibrium(r):
    d=r['initial_equilibrium']
    if d['is_equilibrium'] is not True:
        return False
    for key in ('scaled_residual','relative_mass_imbalance','max_relative_pressure_mismatch',
                'max_relative_density_mismatch'):
        if not 0<=number(d[key])<=(1e-12 if key=='relative_mass_imbalance' else 1e-8):
            return False
    initial=r['summary']['initial']
    for k,target,limit in [('node_pressure_pa_abs',P,0.01),('pipe_pressure_pa_abs',P,0.01),
                           ('element_inlet_flow_kg_s',0,1e-6),('pipe_flow_kg_s',0,1e-6)]:
        need(initial[k]['coverage']==dict(complete=1,missing=0,partial=0),'couverture initiale '+k)
        for label in ('min','max'):
            value=initial[k][label]
            if value['time_s']!=0 or abs(number(value['value'])-target)>limit:
                return False
    return True


def stock_origin(initial):
    # Le stock inféré par l'EOS ne remplace jamais la publication manquante.
    bounds=[M0*(number(initial['pipe_pressure_pa_abs'][label]['value'])/P) for label in ('min','max')]
    stock=initial['linepack_kg']
    if (stock['min'] is None and stock['max'] is None
        and stock['coverage']==dict(complete=0,missing=1,partial=0)):
        ok=None
    else:
        need(stock['coverage']==dict(complete=1,missing=0,partial=0),'couverture du stock initial')
        ok=all(stock[k]['time_s']==0 and abs(number(stock[k]['value'])-M0)<=M0*1e-11
               for k in ('min','max'))
    return dict(published_ok=ok,estimated_from_pipe_pressure_kg=bounds,expected_kg=M0)


def grid(times,dt,action):
    # En pas imposé, le saut de commande redémarre avec dt/2. Le raccord
    # au temps final répartit la queue entre pas admissibles (fit_interval).
    k=round(action/dt)
    extra=int(action<H)
    need(action==k*dt and len(times)==round(H/dt)+extra and times[-1]==H
         and times[:k]==[i*dt for i in range(1,k+1)]
         and (not extra or times[k]==action+dt/2)
         and all(dt/2<=b-a<=dt for a,b in zip(times,times[1:])),
         'grille des états incomplète ou incohérente')


def reference_pressure(t,ref,action):
    if t in ref:
        return ref[t][0],()
    need(t>action,'référence absente avant la commande')
    h=TRAVEL/C['characteristics_cells'][-1]
    a=math.floor(t/h)*h
    p,q=ref[a][0],ref[a+h][0]
    return p+(q-p)*((t-a)/h),(p,q)


def metric(values,target):
    return [abs(number(v)-ref) for v,ref in zip(values,target,strict=True)]


def update(out,errors,t):
    for k,value in zip(LABELS,errors,strict=True):
        if k not in out or value>out[k]['absolute']:
            out[k]={'absolute':value,'time_s':t}


def decisions(r,threshold,dt,close):
    events=r.get('events',[])
    failures=[]
    if r['conditional_monitoring']!=dict(status='sampled',unresolved_intervals=[]):
        failures.append('surveillance non résolue')
    if not close:
        if events:
            failures.append('fausse fermeture')
        return H,failures
    if len(events)!=1:
        return H,failures+['fermeture absente ou répétée']
    event=events[0]
    start,hit,action=[number(event[k]) for k in ('bracket_start_s','trigger_time_s','action_time_s')]
    pressures={s['time_s']:s['pressure_pa_abs']['end'] for s in r['accepted_steps']}
    if (event['event_id']!='isolate' or event['tolerance_met'] is not True or
        (start,hit)!=(math.floor(T/dt)*dt,math.ceil(T/dt)*dt) or hit!=action or
        pressures[hit]!=event['trigger_value'] or not pressures[start]>threshold>pressures[hit]
        or any(p<threshold for t,p in pressures.items() if t<=start)):
        failures.append('franchissement ou commande')
    if r.get('restart_euler_steps',0)<1:
        failures.append('reprise Euler absente')
    return action,failures


def day(r,threshold,dt,close,ref):
    if r['status']!='converged':
        return dict(failures=[r.get('reason',r['status'])],end_s=r.get('last_accepted_time_s'))
    series=r['accepted_steps']
    times=[s['time_s'] for s in series]
    need(r['output_mode']=='all_steps' and r['accepted_step_count']==len(times)
         and r['last_accepted_time_s']==H and times and times[-1]==H,
         'grille des états incomplets')
    action,failures=decisions(r,threshold,dt,close)
    grid(times,dt,action)
    origin=stock_origin(r['summary']['initial'])
    if origin['published_ok'] is False:
        failures.append('stock initial')
    if r.get('step_reductions'):
        failures.append('pas réduits')
    if not equilibrium(r):
        failures.append('équilibre initial')
    kept=next(s['linepack_kg'] for s in series if s['time_s']==action)
    ac,mo,common={},{},{}
    worst_step,drift,closed,link,signed,absolute=0.,0.,0.,0.,0.,0.
    pressure=[]
    interpolated=[]
    for step in series:
        t=step['time_s']
        p=number(step['pressure_pa_abs']['end'])
        pressure.append((t,p))
        if abs(number(step['pressure_pa_abs']['source'])-(P-ramp(t)[0]))>0.01:
            failures.append('pression imposée')
        stock=number(step['linepack_kg'])
        require_stock=stock > 0
        need(require_stock,'stock')
        gate=number(step['inlet_mass_flow_kg_s']['gate'])
        pipe=number(step['inlet_mass_flow_kg_s']['pipe'])
        link=max(link,abs(gate-pipe))
        closed=max(closed,abs(number(step['outlet_mass_flow_kg_s']['pipe'])))
        if t>action:
            closed=max(closed,abs(gate),abs(pipe))
            drift=max(drift,abs(stock-kept))
        if t<=action and gate>=0:
            failures.append('sens du débit avant fermeture')
        residual=number(step['linepack_balance_error_kg'])
        worst_step=max(worst_step,abs(residual)/stock)
        signed+=residual
        absolute+=abs(residual)
        measured=(p,gate,stock)
        rp,neighbors=reference_pressure(t,ref,action)
        if neighbors:
            # Contrôle conservateur supplémentaire face aux deux points encadrants.
            edge_error=max(abs(p-v) for v in neighbors)
            interpolated.append(dict(time_s=t,neighbor_max_error_pa=edge_error))
            if edge_error>LIMITS['pressure_pa']:
                failures.append('pression non résolue entre instants de référence')
        for out,oracle,pt in [(ac,acoustic,acoustic(t)[0]),(mo,ref.__getitem__,rp)]:
            expected=(pt,oracle(t)[1] if t<=action else 0.,oracle(min(t,action))[2])
            errors=metric(measured,expected)
            update(out,errors,t)
            if out is mo and t%0.5==0 and t<=6.5:
                update(common,errors,t)
    if worst_step>C['step_relative_mass'] or abs(signed)>C['final_relative_mass']*stock:
        failures.append('bilan')
    if link>=1e-9 or closed>=C['closed_flow_kg_s'] or drift>C['retained_kg']:
        failures.append('ports ou conservation après fermeture')
    summary=r['summary']
    if (summary['residual']['signed_kg']!=signed or summary['residual']['absolute_kg']!=absolute
        or summary['accepted_steps']!=len(series) or summary['last_accepted_time_s']!=H):
        failures.append('bilan divergent du résumé')
    for label,out in [('acoustique',ac),('caractéristiques',mo)]:
        failures.extend(label+' '+k for k in LABELS if out[k]['absolute']>LIMITS[k])
    worst=min(pressure,key=lambda row:row[1])
    if worst[1]>=C['minimum_pa']:
        failures.append('dépassement attendu absent')
    if close:
        delayed=action-T
        retained=abs(kept-acoustic(T)[2])
        if delayed<0 or retained>LIMITS['stock_kg']+Q*delayed:
            failures.append('stock au temps du franchissement')
    arrival=crossing(pressure,P-100)
    if arrival is None:
        failures.append('repère de propagation absent')
    result=dict(failures=list(dict.fromkeys(failures)),trigger=close,action_s=action if close else None,
                initial_stock=origin,interpolated_pressure=interpolated,accepted_steps=len(times),
                restart_euler_steps=r.get('restart_euler_steps',0),
                end_s=times[-1],bracket=r.get('events',[]),pressure_margin_pa=worst[1]-C['minimum_pa'],
                margin_at_s=worst[0],minimum_pa=worst[1],acoustic=ac,characteristics=mo,common=common,
                signal_100pa_s=arrival,arrival_minus_acoustic_s=None if arrival is None else arrival-5.6,
                worst_step_relative=worst_step,signed_kg=signed,absolute_kg=absolute,
                max_closed_kg_s=closed,max_junction_error_kg_s=link,
                retained_drift_kg=drift,final_kg=stock,initial_equilibrium=r['initial_equilibrium'])
    if close:
        result.update(delay_s=delayed,retained_error_kg=retained)
    return result


def provenance(folder,journal):
    session=load(folder/'session.json')
    need(session['contract']==SHA,'contrat navigateur')
    stamps={}
    for line in journal.read_text().splitlines():
        if line.startswith('R03-WEB '):
            record=json.loads(line[8:])
            name=record['name']
            need(name not in stamps and Path(name).name==name,'nom de pièce ambigu')
            need(sha256((folder/name).read_bytes()).hexdigest()==record['sha256'],'empreinte '+name)
            stamps[name]=record['sha256']
    expected={'session.json','network.json'}
    for n,_ in C['grids']:
        expected.add(f'{n}-report.json')
        for tag in ('close','open'):
            expected.update(f'{n}-{tag}.'+suffix for suffix in
                            ('request.json','export.json','batch.json','csv'))
    return session,sorted(expected-stamps.keys())


def restitution(report,r,doc,path,measured):
    for k in ('run_id','status','summary','model_stamp','initial_equilibrium',
              'events','conditional_monitoring','last_accepted_time_s'):
        need(report[k]==r.get(k),'rapport '+k)
    need(report['published_step_count']==r['accepted_step_count'] and
         report['network_sha256']==doc['network_sha256'] and report['requested_end_s']==H,'rapport')
    with path.open(encoding='utf-8-sig',newline='') as f:
        rows=[row for row in csv.DictReader(f) if row['object_kind']=='node' and row['object_id']=='end']
    need(len(rows)==1 and rows[0]['network_sha256']==doc['network_sha256']
         and rows[0]['run_id']==r['run_id'] and float(rows[0]['time_s'])==measured['margin_at_s']
         and float(rows[0]['pressure [Pa abs]'])==measured['minimum_pa'],'CSV pression/temps')


def refinement(first,second,close):
    issues=[]
    for k in LABELS:
        if second['common'][k]['absolute']>C['refinement_ratio']*first['common'][k]['absolute']:
            issues.append('raffinement '+k)
    if close:
        for k in ('delay_s','retained_error_kg'):
            if second[k]>C['refinement_ratio']*first[k]:
                issues.append('raffinement '+k)
    return issues


def audit(folder,journal):
    session,missing=provenance(folder,journal)
    doc=load(folder/'network.json')
    network(doc)
    ref,comparison=references()
    output=dict(contract_sha256=SHA,network_sha256=doc['network_sha256'],session=session,
                missing=missing,reference=comparison,studies={})
    ids=set()
    prior={}
    accepted=True
    for n,dt in C['grids']:
        for tag in ('close','open'):
            name=f'{n}-{tag}'
            close=tag=='close'
            measured={'failures':[]}
            try:
                req=load(folder/(name+'.request.json'))
                threshold=request(req,doc,n,dt,close)
                data=load(folder/(name+'.export.json'))
                need(data['kind']=='transient' and data['network_id']==doc['network_id']
                     and data['schema_version']=='gazflow-export/v2','provenance')
                r=data['result']
                model(r,doc,n,dt)
                measured=day(r,threshold,dt,close,ref)
                measured['run_id']=r['run_id']
                if 'initial_stock' in measured and measured['initial_stock']['published_ok'] is None:
                    missing.append(name+' stock initial non publié')
                batch=load(folder/(name+'.batch.json'))
                need(batch['run_id']!=r['run_id'] and not ids.intersection([batch['run_id'],r['run_id']]),
                     'exécutions dupliquées')
                ids.update([r['run_id'],batch['run_id']])
                only=lambda x:{k:v for k,v in x.items() if k not in ('run_id','calendar_origin')}
                if only(r)!=only(batch):
                    measured['failures'].append('flux/lot différents')
                if 'common' in measured:
                    if tag in prior:
                        measured['failures'].extend(refinement(prior[tag],measured,close))
                    prior[tag]=measured
                    report=load(folder/f'{n}-report.json')
                    restitution(report['reference' if close else 'variant'],r,doc,
                                folder/(name+'.csv'),measured)
            except (KeyError,ValueError,TypeError,IndexError,OSError,StopIteration,ArithmeticError) as err:
                measured['incomplete']=str(err)
                missing.append(name+' '+str(err))
            if measured['failures']:
                accepted=False
            output['studies'][name]=measured
    output['complete']=not missing and not session['errors']
    output['checks_passed']=output['complete'] and accepted
    output['physical_pressure_constraint_satisfied']=False if any(
        case.get('pressure_margin_pa',0)<0 for case in output['studies'].values()) else None
    return output


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder',type=Path)
    parser.add_argument('journal',type=Path)
    args=parser.parse_args()
    try:
        result=audit(args.folder,args.journal)
        print(json.dumps(result,indent=2,ensure_ascii=False,allow_nan=False))
        raise SystemExit(0 if result['checks_passed'] else 1 if result['complete'] else 2)
    except (ValueError,TypeError,IndexError,KeyError,OSError,ArithmeticError) as err:
        print(json.dumps(dict(complete=False,error=str(err)),ensure_ascii=False))
        raise SystemExit(2)
