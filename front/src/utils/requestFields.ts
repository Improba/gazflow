import type { components } from 'src/services/apiV2.generated';

type Schema = components['schemas'];
export type RequestFields = Record<string, unknown>;
export type ControlMode = Schema['ContingencyRequest']['mode'];
type Outage = Schema['Outage'];
export type OutageOption = { value: string; label: string; outage: Outage };

export const basicSearch = { seed: 421, max_starts: 2, max_configurations: 4, mass_tolerance_kg_s: 1e-6 };
export const searchFields = [
  { key: 'max_starts', label: 'Nombre maximal de démarrages' },
  { key: 'max_configurations', label: 'Nombre maximal de configurations' },
  { key: 'mass_tolerance_kg_s', label: 'Tolérance massique (kg/s)' },
  { key: 'seed', label: 'Graine de recherche' },
] as const;

export function requestObject(value: unknown): RequestFields | undefined {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
    ? value as RequestFields : undefined;
}

export function readField(value: unknown, path: readonly string[]): unknown {
  return path.reduce<unknown>((branch, key) => {
    const object = requestObject(branch);
    return object && Object.hasOwn(object, key) ? object[key] : undefined;
  }, value);
}

/** Apply a single form edit while keeping the other branches of the JSON draft. */
export function updateField(request: RequestFields, path: readonly string[], value: unknown): RequestFields {
  const [key, ...rest] = path;
  if (key === undefined) throw new Error('Champ introuvable.');
  if (!rest.length) {
    if (value !== undefined) return { ...request, [key]: value };
    const next = { ...request };
    delete next[key];
    return next;
  }
  const previous = Object.hasOwn(request, key) ? request[key] : undefined;
  const branch = requestObject(previous);
  if (previous !== undefined && !branch) {
    throw new Error('Ce champ possède une structure à corriger dans la configuration JSON.');
  }
  return { ...request, [key]: updateField(branch ?? {}, rest, value) };
}

export function isInlineNomination(value: unknown): boolean {
  const item = requestObject(value);
  return item?.boundaries != null || item?.gaslib_scn != null;
}

function blankFixed(value: unknown): boolean {
  const item = requestObject(value);
  return !!item && Object.entries(item).every(([key, field]) => {
    const map = requestObject(field);
    return ['pressure_pa_abs', 'mass_injection_kg_s', 'stations'].includes(key) && !!map && !Object.keys(map).length;
  });
}

function defaultSearch(value: unknown): boolean {
  const item = requestObject(value);
  return !!item && Object.keys(item).length === searchFields.length &&
    searchFields.every(({ key }) => item[key] === basicSearch[key]);
}

export function updateControlMode(request: RequestFields, mode: ControlMode): RequestFields {
  if (request.mode === mode) return request;
  const adjustable = mode === 'adjustable_controls';
  const obsolete = adjustable ? 'fixed_conditions' : 'search';
  const previous = request[obsolete];
  if (previous !== undefined && previous !== null && !(adjustable ? blankFixed(previous) : defaultSearch(previous))) {
    throw new Error('Les paramètres de la méthode actuelle sont renseignés. Choisissez la nouvelle méthode dans le JSON complet.');
  }
  const next = updateField(request, [obsolete], undefined);
  const needed = adjustable ? 'search' : 'fixed_conditions';
  const defaults = adjustable ? { ...basicSearch } : { pressure_pa_abs: {} };
  return { ...next, mode, [needed]: next[needed] ?? defaults };
}

const outageLabels: Record<Outage['kind'], string> = {
  pipe: 'Conduite', valve: 'Vanne', regulator: 'Régulateur',
  station: 'Station', machine: 'Machine', entry: 'Entrée',
};

export function outageOption(outage: Outage): OutageOption {
  const value = JSON.stringify([outage.kind, outage.id, outage.station_id ?? null]);
  const label = `${outageLabels[outage.kind]} · ${outage.station_id ? `${outage.station_id} / ` : ''}${outage.id}`;
  return { value, label, outage };
}

export function readOutages(value: unknown): OutageOption[] | undefined {
  if (!Array.isArray(value)) return undefined;
  const options: OutageOption[] = [];
  for (const entry of value) {
    const item = requestObject(entry);
    if (!item || typeof item.kind !== 'string' || !Object.hasOwn(outageLabels, item.kind) ||
        typeof item.id !== 'string' || !item.id.trim() ||
        (item.kind === 'machine' && (typeof item.station_id !== 'string' || !item.station_id.trim())) ||
        (item.kind !== 'machine' && Object.hasOwn(item, 'station_id'))) return undefined;
    options.push(outageOption(item as Outage));
  }
  return options;
}

/** Mirror the server's contingency catalogue for the selected network document. */
export function availableOutages(network: Schema['Network']): OutageOption[] {
  const outages = network.nodes.flatMap<Outage>(node =>
    node.kind === 'entry' ? [{ kind: 'entry', id: node.id }] : []);
  for (const edge of network.edges) {
    const id = edge.id;
    switch (edge.kind) {
      case 'pipe':
      case 'short_pipe':
        outages.push({ kind: 'pipe', id });
        break;
      case 'valve':
      case 'cv_valve':
      case 'check_valve':
        outages.push({ kind: 'valve', id });
        break;
      case 'regulator':
        outages.push({ kind: 'regulator', id });
        break;
      case 'compressor_station':
        outages.push({ kind: 'station', id });
        for (const machine of edge.equipment?.compressors ?? []) {
          outages.push({ kind: 'machine', id: machine.id, station_id: id });
        }
        break;
    }
  }
  return outages.map(outageOption).sort((a, b) => a.label.localeCompare(b.label, 'fr'));
}

export function validSearch(key: (typeof searchFields)[number]['key'], value: unknown): boolean {
  if (typeof value !== 'number' || !Number.isFinite(value)) return false;
  if (key === 'mass_tolerance_kg_s') return value > 0;
  if (key === 'seed') return Number.isSafeInteger(value) && value >= 0;
  return Number.isSafeInteger(value) && value > 0 && (key !== 'max_starts' || value <= 0xffff_ffff);
}

/** Refuse edits or submissions that would round a large integer or replace infinity with null. */
export function representable(value: unknown): boolean {
  if (typeof value === 'number') return Number.isFinite(value) && (!Number.isInteger(value) || Number.isSafeInteger(value));
  if (Array.isArray(value)) return value.every(representable);
  const item = requestObject(value);
  return item ? Object.values(item).every(representable) : true;
}

export function nominationIssue(value: unknown, networkId: string, ids: string[], boundaryNodes: string[]): string {
  const nomination = requestObject(value);
  if (!nomination) return 'Renseignez la nomination.';
  const storedId = nomination.nomination_id;
  const sources = [storedId, nomination.boundaries, nomination.gaslib_scn].filter(source => source != null);
  if (sources.length !== 1) return 'Choisissez une seule source pour la nomination.';
  if (storedId != null && (typeof storedId !== 'string' || !ids.includes(storedId))) {
    return 'Choisissez une nomination enregistrée sur ce réseau.';
  }
  const node = nomination.verification_pressure_node;
  const pressure = nomination.verification_initial_pressure_pa_abs;
  if (node == null && pressure == null && networkId === 'GasLib-11' &&
      ['GasLib_11_scenario', 'nomination_jour', 'nomination_pointe'].some(id => id === storedId)) return '';
  if (typeof node !== 'string' || !boundaryNodes.includes(node) ||
      typeof pressure !== 'number' || !Number.isFinite(pressure) || pressure <= 0) {
    return 'Choisissez le nœud nominé de référence et renseignez une pression absolue initiale positive.';
  }
  if (nomination.boundaries != null && !Object.hasOwn(requestObject(nomination.boundaries) ?? {}, node)) {
    return 'Le nœud de référence doit figurer dans les frontières de la nomination.';
  }
  return '';
}

/** The form shows absolute bar. JSON and the API always carry absolute Pa. */
export function inputScale(path: string[]): number {
  if (path[0] === 'fixed_conditions') return path[1] === 'pressure_pa_abs' ? 1e5 : 1;
  return path[1] === 'verification_initial_pressure_pa_abs' ? 1e5 : 1;
}
