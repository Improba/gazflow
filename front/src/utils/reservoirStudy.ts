import type { ReservoirRun, ReservoirStudy } from 'src/services/apiV2';

type Contact = NonNullable<ReservoirRun['first_constraint']>;
type NumberInput<T> = { [K in keyof T]: number | string | null };
export type ReservoirDraft = NumberInput<Omit<ReservoirStudy, 'envelope' | 'phases'>> & {
  envelope: NumberInput<ReservoirStudy['envelope'][number]>[];
  phases: NumberInput<ReservoirStudy['phases'][number]>[];
};

export const reservoirFields = [
  { key: 'initial_inventory_kg', label: 'Stock initial', unit: 'kg' },
  { key: 'volume_m3', label: 'Volume fixe', unit: 'm³' },
  { key: 'temperature_k', label: 'Température constante', unit: 'K' },
  { key: 'specific_gas_constant_j_kg_k', label: 'Constante spécifique du gaz', unit: 'J/(kg·K)' },
  { key: 'time_resolution_s', label: 'Résolution du premier contact', unit: 's' },
] as const;

export const envelopeFields = [
  { key: 'inventory_kg', label: 'Stock', unit: 'kg' },
  { key: 'max_injection_kg_s', label: 'Capacité d’injection', unit: 'kg/s' },
  { key: 'max_withdrawal_kg_s', label: 'Capacité de soutirage', unit: 'kg/s' },
] as const;

export const phaseFields = [
  { key: 'duration_s', label: 'Durée', unit: 's' },
  { key: 'injection_kg_s', label: 'Injection demandée', unit: 'kg/s' },
  { key: 'withdrawal_kg_s', label: 'Soutirage demandé', unit: 'kg/s' },
] as const;

export const constraintLabels: Record<Contact['constraints'][number], string> = {
  minimum_inventory: 'Plancher de stock',
  maximum_inventory: 'Plafond de stock',
  injection_capacity: 'Capacité d’injection',
  withdrawal_capacity: 'Capacité de soutirage',
};

export const reservoirFormat = 'gazflow-reservoir-study/v1';

export function newEnvelopePoint() {
  return { inventory_kg: null, max_injection_kg_s: null, max_withdrawal_kg_s: null };
}

export function newReservoirPhase() {
  return { duration_s: null, injection_kg_s: null, withdrawal_kg_s: null };
}

export function blankReservoir(): ReservoirDraft {
  return {
    initial_inventory_kg: null, volume_m3: null, temperature_k: null, specific_gas_constant_j_kg_k: null,
    time_resolution_s: null, envelope: [newEnvelopePoint(), newEnvelopePoint()], phases: [newReservoirPhase()],
  };
}

export function exampleReservoir(): ReservoirStudy {
  return {
    volume_m3: 1000, temperature_k: 300, specific_gas_constant_j_kg_k: 500, initial_inventory_kg: 18_000,
    time_resolution_s: 0.1,
    envelope: [
      { inventory_kg: 7200, max_injection_kg_s: 10, max_withdrawal_kg_s: 10 },
      { inventory_kg: 20_000, max_injection_kg_s: 10, max_withdrawal_kg_s: 10 },
    ],
    phases: [{ duration_s: 4000, injection_kg_s: 2, withdrawal_kg_s: 5 }],
  };
}

function object(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function fields(value: unknown, keys: readonly string[], label: string) {
  if (!object(value) || Object.keys(value).length !== keys.length || keys.some(key => !Object.hasOwn(value, key))) {
    throw new Error(`${label} contient des champs manquants ou inconnus.`);
  }
  return value;
}

function numeric(value: unknown, label: string, strict = true): number {
  if (typeof value !== 'number' || !Number.isFinite(value) || (strict ? value <= 0 : value < 0)) {
    throw new Error(`${label} doit être ${strict ? 'strictement positif' : 'positif ou nul'}.`);
  }
  return value;
}

export function reservoirRequest(value: unknown): ReservoirStudy {
  const data = fields(value, [...reservoirFields.map(field => field.key), 'envelope', 'phases'], 'Le dossier');
  if (!Array.isArray(data.envelope) || data.envelope.length < 2) {
    throw new Error('L’enveloppe doit contenir au moins deux points.');
  }
  if (!Array.isArray(data.phases) || !data.phases.length) throw new Error('Ajouter au moins une phase.');

  const envelope = data.envelope.map((point, index) => {
    const label = `Point ${index + 1} de l’enveloppe`;
    const row = fields(point, envelopeFields.map(field => field.key), label);
    return {
      inventory_kg: numeric(row.inventory_kg, `Le stock du point ${index + 1}`),
      max_injection_kg_s: numeric(row.max_injection_kg_s, `Le débit maximal d’injection du point ${index + 1}`, false),
      max_withdrawal_kg_s: numeric(row.max_withdrawal_kg_s, `Le débit maximal de soutirage du point ${index + 1}`, false),
    };
  });
  if (envelope.some((point, index) => index > 0 && point.inventory_kg <= envelope[index - 1].inventory_kg)) {
    throw new Error('Saisir les points d’enveloppe par stock strictement croissant.');
  }
  const initial = numeric(data.initial_inventory_kg, 'Le stock initial');
  if (initial < envelope[0].inventory_kg || initial > envelope[envelope.length - 1].inventory_kg) {
    throw new Error('Le stock initial doit se trouver entre les deux bornes de l’enveloppe.');
  }
  const phases = data.phases.map((point, index) => {
    const number = index + 1;
    const row = fields(point, phaseFields.map(field => field.key), `La phase ${number}`);
    return {
      duration_s: numeric(row.duration_s, `Le temps de la phase ${number}`),
      injection_kg_s: numeric(row.injection_kg_s, `Le débit d’injection de la phase ${number}`, false),
      withdrawal_kg_s: numeric(row.withdrawal_kg_s, `Le débit de soutirage de la phase ${number}`, false),
    };
  });
  return {
    initial_inventory_kg: initial,
    volume_m3: numeric(data.volume_m3, 'Le volume'),
    temperature_k: numeric(data.temperature_k, 'Le réglage de température'),
    specific_gas_constant_j_kg_k: numeric(data.specific_gas_constant_j_kg_k, 'Le coefficient spécifique du gaz'),
    time_resolution_s: numeric(data.time_resolution_s, 'Le pas de restitution du premier contact'),
    envelope, phases,
  };
}

export function readReservoirFile(text: string): ReservoirStudy {
  let value: unknown;
  try { value = JSON.parse(text); } catch { throw new Error('Le dossier doit contenir un JSON lisible.'); }
  if (!object(value) || value.schema_version !== reservoirFormat) throw new Error('Format de dossier réservoir inconnu.');
  return reservoirRequest(value.request);
}

/** Present server observations, adding only differences and sums of returned masses. */
export function summarizeReservoir(result: ReservoirRun, phaseCount: number) {
  const positive = (value: number) => Number.isFinite(value) && value > 0;
  const nonnegative = (value: number) => Number.isFinite(value) && value >= 0;
  const validState = (state: ReservoirRun['initial']) =>
    state != null && positive(state.inventory_kg) && positive(state.pressure_pa_abs);
  const refuse = () => { throw new Error('Le service a renvoyé un résultat de réservoir incomplet ou incohérent.'); };
  if (!validState(result?.initial) || !Array.isArray(result.phases) || !phaseCount
      || result.phases.length !== phaseCount) return refuse();
  let time = 0;
  let deficit = 0;
  let refusedInjection = 0;
  for (const phase of result.phases) {
    if (!phase || !positive(phase.end_time_s) || phase.end_time_s <= time || !validState(phase.state)
        || ![phase.injected_kg, phase.withdrawn_kg, phase.unserved_withdrawal_kg,
          phase.unaccepted_injection_kg].every(nonnegative)) return refuse();
    time = phase.end_time_s;
    deficit += phase.unserved_withdrawal_kg;
    refusedInjection += phase.unaccepted_injection_kg;
  }
  const event = result.first_constraint;
  if (event !== null && (!event || ![event.earliest_s, event.time_s, event.latest_s].every(nonnegative)
      || event.earliest_s > event.time_s || event.time_s > event.latest_s || event.latest_s > time
      || !Array.isArray(event.constraints) || !event.constraints.length
      || event.constraints.some(constraint => !Object.hasOwn(constraintLabels, constraint)))) return refuse();
  if (![deficit, refusedInjection].every(nonnegative)) return refuse();
  const final = result.phases[result.phases.length - 1].state;
  return {
    final, time, deficit, refusedInjection, contact: event,
    stockContact: event?.constraints.some(constraint => constraint === 'minimum_inventory' || constraint === 'maximum_inventory') ?? false,
    variation: final.inventory_kg - result.initial.inventory_kg,
  };
}
