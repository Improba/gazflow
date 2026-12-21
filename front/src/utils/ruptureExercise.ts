import type { NetworkDocument } from 'src/services/apiV2';

type Pipe = Extract<NetworkDocument['network']['edges'][number], {kind:'pipe'}>;
export type Leg = { pipe_id: string; origin: string };
export type Exercise = {
  route: Leg[];
  distance_km: number;
  opening: number;
  unit: 'mm' | 'percent_diameter';
  back_pressure_bar_abs: number;
  time_s: number;
};
export const maxExerciseBytes = 64 * 1024;
const format = 'gazflow-rupture-exercise/v1';
const purpose = 'geometry_only_no_simulation';
const limit = 128;

function ensure(condition: unknown, reason: string): asserts condition {
  if (!condition) throw new Error(reason);
}

export function pipesOf(doc: NetworkDocument) {
  return new Map(doc.network.edges.filter((e): e is Pipe => e.kind === 'pipe').map(e => [e.id, e]));
}

export function trace(pipes: Map<string, Pipe>, route: Leg[]) {
  ensure(Array.isArray(route) && route.length <= limit, 'Le tracé accepte au plus 128 conduites.');
  const visited = new Set<string>();
  let total = 0;
  let end: string | undefined;
  const segments = route.map(leg => {
    ensure(leg && typeof leg === 'object' && Object.keys(leg).length === 2, 'Étape de tracé incorrecte.');
    const { pipe_id, origin } = leg;
    const pipe = pipes.get(pipe_id);
    ensure(pipe && (origin === pipe.from || origin === pipe.to), 'Conduite ou origine inconnue sur cette révision.');
    ensure(end === undefined || origin === end, 'Le tracé doit être continu.');
    visited.add(origin);
    const destination = origin === pipe.from ? pipe.to : pipe.from;
    ensure(!visited.has(destination), 'Le tracé ne doit pas repasser par un nœud.');
    visited.add(destination);
    end = destination;
    const start = total;
    total += pipe.length_m;
    ensure(Number.isFinite(total) && total > start && Number.isFinite(pipe.diameter_m) && pipe.diameter_m > 0,
      'Dimensions de conduite hors plage.');
    return { pipe, origin, destination, start, end: total };
  });
  return { segments, total, visited, end };
}

// An explicit direction also allows the first leg to run against the stored orientation.
export function extensions(pipes: Map<string, Pipe>, route: Leg[]) {
  const {end, visited} = trace(pipes, route);
  const options = [];
  if (route.length < limit) {
    for (const pipe of pipes.values()) {
      if (pipe.from === pipe.to) continue;
      for (const [origin, dest] of [[pipe.from, pipe.to], [pipe.to, pipe.from]]) {
        if ((end === undefined || end === origin) && !visited.has(dest)) {
          options.push({ label: pipe.id + ' · ' + origin + ' → ' + dest, leg: {pipe_id: pipe.id, origin} });
        }
      }
    }
  }
  return options;
}

export function locate(pipes: Map<string, Pipe>, exercise: Exercise) {
  const { route, time_s, distance_km, opening, unit, back_pressure_bar_abs } = exercise;
  const {segments, total} = trace(pipes, route);
  ensure(segments.length, 'Choisir au moins une conduite.');
  ensure([time_s, distance_km, opening, back_pressure_bar_abs].every(Number.isFinite)
    && time_s >= 0 && distance_km > 0 && opening > 0 && back_pressure_bar_abs > 0
    && Number.isFinite(back_pressure_bar_abs * 1e5), 'Vérifier le temps, le point kilométrique, le diamètre et la pression absolue.');
  const pk = distance_km * 1000;
  // Keep the millimetre around a junction unassigned, including kilometre conversion roundoff.
  const leg = segments.find(s => pk - s.start > 0.001 && s.end - pk > 0.001);
  ensure(leg, 'Placer le point à l’intérieur d’une conduite, à plus de 1 mm des nœuds.');
  ensure(unit === 'mm' || unit === 'percent_diameter', 'Unité du diamètre inconnue.');
  const bore = leg.pipe.diameter_m * 1000;
  ensure(Number.isFinite(bore) && opening <= (unit === 'mm' ? bore : 100), 'Le trou dépasse le diamètre de la conduite.');
  const diameter = unit === 'mm' ? opening : bore * (opening / 100);
  const areaPercent = 100 * (diameter / bore) ** 2;
  ensure(areaPercent > 0 && areaPercent <= 100, 'Section de passage hors plage.');
  const from = leg.origin === leg.pipe.from ? pk - leg.start : leg.end - pk;
  return { pipe: leg.pipe, from, diameter, areaPercent, total, pk };
}

export function encodeExercise(doc: NetworkDocument, exercise: Exercise) {
  locate(pipesOf(doc), exercise);
  const data = JSON.stringify({ schema: format, purpose, network_id: doc.network_id,
    network_sha256: doc.network_sha256, exercise }, null, 2);
  ensure(new TextEncoder().encode(data).length <= maxExerciseBytes, 'La fiche dépasse 64 Kio.');
  return data;
}

export function decodeExercise(doc: NetworkDocument, text: string): Exercise {
  ensure(new TextEncoder().encode(text).length <= maxExerciseBytes, 'La fiche dépasse 64 Kio.');
  const raw = JSON.parse(text);
  ensure(raw?.schema === format && raw.purpose === purpose && Object.keys(raw).length === 5,
    'Fiche de préparation de rupture attendue, sans résultat de simulation.');
  ensure(raw.network_id === doc.network_id && raw.network_sha256 === doc.network_sha256,
    'Le réseau ou sa révision diffère de la fiche.');
  const e = raw.exercise;
  ensure(e && typeof e === 'object' && Object.keys(e).length === 6, 'Paramètres de la fiche invalides.');
  locate(pipesOf(doc), e);
  return e;
}
