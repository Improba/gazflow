import type { SteadyRequest } from '../services/apiV2';

type JsonObject = Record<string, unknown>;
type Conditions = SteadyRequest['conditions'];
type FlowInput = { node: string; flow: number | null };

const conditionFields = [
  'pressure_pa_abs', 'mass_injection_kg_s', 'normal_volume_flow', 'closed_elements',
  'regulation', 'stations', 'bypass_directions',
] satisfies readonly (keyof Conditions)[];
const explicitFields = ['model_options', 'solver_options', 'closure'] as const;
const referenceFields = ['temperature_k', 'pressure_pa'];
type ExplicitModel = Pick<Extract<SteadyRequest, { closure: object }>, (typeof explicitFields)[number]>;
type Model = { preset: string; model_options?: never } | ExplicitModel;

// Check even optional fields against the generated API when the contract evolves.
const modelFields = Object.keys({
  eos: true, friction: true, convective_term: true, thermal: true, quality: true,
  reference_conditions: true, pipe_storage: true,
} satisfies Record<keyof ExplicitModel['model_options'], true>);
const solverFields = Object.keys({
  relative_tolerance: true, continuity_tolerance: true, ncp_switch_residual: true,
  max_iterations: true, integrator: true, step_control: true, composition_coupling: true,
} satisfies Record<keyof ExplicitModel['solver_options'], true>);

function object(value: unknown, label: string): JsonObject {
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) return value as JsonObject;
  throw new Error(`${label} doit contenir un objet JSON.`);
}

function checkFinite(value: unknown, path: string): void {
  if (typeof value === 'number' && !Number.isFinite(value)) {
    throw new Error(`${path} doit contenir une valeur finie.`);
  }
  if (value !== null && typeof value === 'object') {
    for (const [key, entry] of Object.entries(value)) checkFinite(entry, `${path}.${key}`);
  }
}

function parseObject(text: string, label: string): JsonObject {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    throw new Error(`${label} doit contenir un objet JSON valide.`);
  }
  const parsed = object(value, label);
  checkFinite(parsed, label);
  return parsed;
}

function knownObject(value: unknown, label: string, fields: readonly string[]): JsonObject {
  const parsed = object(value, label);
  for (const key of Object.keys(parsed)) {
    if (!fields.includes(key)) throw new Error(`Champ inconnu dans ${label} (${key}).`);
  }
  return parsed;
}

function numericMap(value: unknown, label: string, positive = false): Record<string, number> {
  const entries = Object.entries(value === undefined ? {} : object(value, label));
  return Object.fromEntries(entries.map(([id, entry]) => {
    if (typeof entry !== 'number' || (positive && entry <= 0)) {
      throw new Error(`${label}.${id} doit contenir ${positive ? 'un nombre strictement positif' : 'un nombre'}.`);
    }
    return [id, entry];
  }));
}

function mergeFlows(mass: Record<string, number>, flows: readonly FlowInput[]): Record<string, number> {
  const guided = new Map<string, number>();
  for (const { node, flow } of flows) {
    if (!node.trim()) throw new Error('Choisir un nœud pour chaque débit massique saisi.');
    if (flow === null || !Number.isFinite(flow)) throw new Error(`Saisir un débit massique fini pour ${node}.`);
    if (guided.has(node)) throw new Error(`Le débit massique de ${node} figure dans plusieurs lignes.`);
    if (Object.hasOwn(mass, node) && mass[node] !== flow) {
      throw new Error(`Le débit massique de ${node} diffère entre la saisie guidée et le JSON.`);
    }
    guided.set(node, flow);
  }
  return { ...mass, ...Object.fromEntries(guided) };
}

function readModel(text: string, preset: string): Model {
  if (!text.trim()) return { preset };
  const options = knownObject(parseObject(text, 'Le JSON des options'), 'les options', ['preset', ...explicitFields]);
  if (Object.hasOwn(options, 'preset')) {
    if (explicitFields.some(key => Object.hasOwn(options, key))) {
      throw new Error('Choisir un préréglage ou un modèle explicite dans le JSON des options.');
    }
    if (typeof options.preset !== 'string' || !options.preset.trim()) {
      throw new Error('Indiquer un préréglage valide dans le JSON des options.');
    }
    return { preset: options.preset };
  }
  if (!explicitFields.every(key => Object.hasOwn(options, key))) {
    throw new Error('Renseigner model_options, solver_options et closure pour un modèle explicite.');
  }
  const model = knownObject(options.model_options, 'model_options', modelFields);
  if (model.reference_conditions !== undefined) {
    knownObject(model.reference_conditions, 'model_options.reference_conditions', referenceFields);
  }
  const solver = knownObject(options.solver_options, 'solver_options', solverFields);
  if (solver.step_control !== undefined) {
    knownObject(solver.step_control, 'solver_options.step_control', [
      'adaptive', 'min_seconds', 'max_seconds', 'max_step_ratio', 'relative_tolerance',
      'absolute_density_kg_m3', 'absolute_flow_kg_s', 'absolute_temperature_k', 'error_estimator',
    ]);
  }
  const closure = knownObject(options.closure, 'closure', [
    'temperature_k', 'mole_fractions', 'eos', 'max_cell_length_m', 'velocity_warning_m_s', 'thermal', 'quality',
  ]);
  const eos = object(closure.eos, 'closure.eos');
  if (eos.model !== (model.eos ?? 'gerg2008')) {
    throw new Error('Choisir la même équation d’état dans model_options.eos et closure.eos.');
  }
  for (const field of ['thermal', 'quality'] as const) {
    if ((model[field] === true) !== (closure[field] != null)) {
      throw new Error(`La configuration closure.${field} doit correspondre à l’option model_options.${field}.`);
    }
  }
  // The engine validates types and physical parameters within the explicit model.
  return options as ExplicitModel;
}

export function steadyRequest(
  networkId: string, node: string, bar: number, preset: string, conditionsText: string, modelText: string,
  flows: readonly FlowInput[] = [],
): SteadyRequest {
  if (!networkId.trim() || !node.trim()) throw new Error('Choisir le réseau et le nœud à pression imposée.');
  const pressure = bar * 1e5;
  if (!Number.isFinite(bar) || !Number.isFinite(pressure) || pressure <= 0) {
    throw new Error('Saisir une pression absolue strictement positive et finie.');
  }

  const input = knownObject(parseObject(conditionsText, 'Le JSON des conditions'), 'les conditions', conditionFields);
  const fixed = numericMap(input.pressure_pa_abs, 'pressure_pa_abs', true);
  const jsonPressure = Object.hasOwn(fixed, node) ? fixed[node] : pressure;
  if (Math.abs(jsonPressure - pressure) > Number.EPSILON * pressure) {
    throw new Error(`La pression du nœud ${node} diffère entre la saisie guidée et le JSON.`);
  }
  const pressures = { ...fixed, [node]: pressure };
  const mass = mergeFlows(numericMap(input.mass_injection_kg_s, 'mass_injection_kg_s'), flows);
  for (const id of Object.keys(mass)) {
    if (Object.hasOwn(pressures, id)) {
      throw new Error(`Une pression et un débit massique sont imposés au même nœud (${id}).`);
    }
  }

  const model = readModel(modelText, preset);
  if (input.normal_volume_flow !== undefined) {
    const normal = object(input.normal_volume_flow, 'normal_volume_flow');
    for (const [id, value] of Object.entries(normal)) {
      if (Object.hasOwn(pressures, id) || Object.hasOwn(mass, id)) {
        throw new Error(`Un débit volumique normal ne peut partager une condition de pression ou de débit massique (${id}).`);
      }
      const flow = knownObject(value, `normal_volume_flow.${id}`, ['value', 'reference']);
      if (typeof flow.value !== 'number') throw new Error(`Saisir un débit volumique normal numérique pour ${id}.`);
      const reference = knownObject(flow.reference, `normal_volume_flow.${id}.reference`, referenceFields);
      if (referenceFields.some(key => {
        const quantity = reference[key];
        return typeof quantity !== 'number' || quantity <= 0;
      })) {
        throw new Error(`Saisir une température et une pression de référence strictement positives pour ${id}.`);
      }
    }
    if (Object.keys(normal).length && model.model_options?.quality !== true) {
      throw new Error('Les débits volumiques normaux exigent un modèle stationnaire avec qualité du gaz.');
    }
  }
  const closed = input.closed_elements;
  if (closed !== undefined && (!Array.isArray(closed) || closed.some(id => typeof id !== 'string' || !id.trim()))) {
    throw new Error('closed_elements doit contenir une liste d’identifiants d’ouvrages.');
  }
  for (const [key, compatible] of [['stations', 'stopped'], ['regulation', 'forced_closed']] as const) {
    if (input[key] === undefined) continue;
    for (const [id, value] of Object.entries(object(input[key], key))) {
      const command = object(value, `${key}.${id}`);
      if (Array.isArray(closed) && closed.includes(id) && command.command !== compatible) {
        throw new Error(`La fermeture de ${id} contredit sa commande dans ${key}.`);
      }
    }
  }
  if (input.bypass_directions !== undefined) {
    for (const [id, direction] of Object.entries(object(input.bypass_directions, 'bypass_directions'))) {
      if (direction !== 'forward' && direction !== 'backward') {
        throw new Error(`Direction de bypass inconnue pour ${id}.`);
      }
    }
  }

  const conditions = {
    ...input,
    pressure_pa_abs: pressures,
    ...(input.mass_injection_kg_s !== undefined || flows.length ? { mass_injection_kg_s: mass } : {}),
  } as Conditions;
  return { ...model, network_id: networkId, conditions };
}

export type StationChoice = 'forced_bypass' | 'stopped' | 'advanced';

/** Require a deliberate command on every station. Never replace a supplied operating point. */
export function applyStationChoices(request: SteadyRequest, stations: string[], choices: ReadonlyMap<string, StationChoice>) {
  const conditions = request.conditions;
  const closed = new Set(conditions.closed_elements);
  const controls = new Map(Object.entries(conditions.stations ?? {}));
  for (const id of stations) {
    const command = choices.get(id);
    const supplied = controls.get(id)?.command ?? (closed.has(id) ? 'stopped' : undefined);
    if (!command || command === 'advanced') {
      if (!supplied) throw new Error(`Indiquez une commande pour la station ${id} ou renseignez-la dans les conditions supplémentaires.`);
    } else {
      if (supplied && supplied !== command) throw new Error(`Deux commandes différentes sont indiquées pour la station ${id}.`);
      controls.set(id, { command });
    }
  }
  if (controls.size) conditions.stations = Object.fromEntries(controls);
  return request;
}
