import { describe, expect, it } from 'vitest';
import type { NetworkDocument } from 'src/services/apiV2';
import { decodeExercise, encodeExercise, extensions, locate, pipesOf, trace, type Exercise } from './ruptureExercise';

const doc: NetworkDocument = {
  network_id:'fixture', network_sha256:'a'.repeat(64),
  network:{
    nodes: ['A','B','C','D'].map(id => ({id,kind:'entry',elevation_m:0})),
    edges:[
      { kind:'pipe', id:'AB', from:'A',to:'B', length_m:800,diameter_m:0.6,roughness_m:0.00001 },
      { kind:'pipe', id:'CB', from:'C',to:'B', length_m:500,diameter_m:0.4,roughness_m:0.00001 },
      { kind:'pipe', id:'CA', from:'C',to:'A', length_m:200,diameter_m:0.3,roughness_m:0.00001 },
      { kind:'short_pipe', id:'BD', from:'B',to:'D' },
    ],
  },
};
const pipes = pipesOf(doc);
const [a,b,c] = [{pipe_id:'AB',origin:'A'}, {pipe_id:'CB',origin:'B'}, {pipe_id:'CA',origin:'C'}];
const study: Exercise = {route:[a,b],distance_km:0.9,opening:25,unit:'percent_diameter',time_s:0,back_pressure_bar_abs:1.01325};

describe('Fiche d’exercice de rupture', () => {
  it('retrouve l’abscisse dans le sens de référence, y compris si le tracé change de sens', () => {
    expect(trace(pipes,study.route).total).toBe(1300);
    expect(extensions(pipes,[])).toHaveLength(6);
    expect(extensions(pipes,[a]).map(o => o.leg)).toEqual([b]);
    expect(extensions(pipes,[a,b])).toEqual([]);
    const p = locate(pipes,study);
    expect(p.pipe.id).toBe('CB');
    expect(p).toMatchObject({from:400, diameter:100, areaPercent:6.25});
    expect(locate(pipes,{...study,unit:'mm',opening:100})).toEqual(p);
    expect(locate(pipes,{...study,opening:100}).areaPercent).toBe(100);
    expect(locate(pipes,{...study,distance_km:0.25}).from).toBe(250);
  });
  it.each([{route:[]}, {route:[a,c]}, {route:[a,b,c]}, {route:[a,a]},
    {route:[a,{pipe_id:'BD',origin:'B'}]}, {distance_km:0.8}, {distance_km:1.3},
    {distance_km:0.8000005}, {distance_km:0}, {time_s:-1}, {time_s:NaN}, {opening:101},
    {back_pressure_bar_abs:0}, {opening:0}, {opening:Infinity}])('bloque une saisie incohérente %o', patch => {
    expect(() => encodeExercise(doc,{...study,...patch})).toThrow();
  });
  it('relit uniquement la géométrie sur la même révision et refuse les prédictions ajoutées', () => {
    const file = encodeExercise(doc,study);
    expect(decodeExercise(doc,file)).toEqual(study);
    expect(() => decodeExercise({...doc, network_sha256:'b'.repeat(64)},file)).toThrow(/révision/);
    const raw = JSON.parse(file);
    for (const patch of [{result:{}},{purpose:'simulate'},{network_id:'other'},
      {exercise:{...study,pressure_drop:5}}, {exercise:{...study,opening:'5'}},
      {exercise:{...study,unit:'percent_area'}}, {exercise:{...study,route:[{...a,result:1}]}}]) {
      expect(() => decodeExercise(doc,JSON.stringify({...raw,...patch}))).toThrow();
    }
    expect(() => decodeExercise(doc,' '.repeat(65537))).toThrow(/64 Kio/);
  });
});
