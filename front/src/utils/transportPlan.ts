import type { NetworkDocument, TransientRequest, TransientResponse, TransientStep } from '../services/apiV2';
import { gasDayBounds, gasDayPeriod, type GasDay } from './gasDay';

type Network = NetworkDocument['network'];
type Initial = TransientRequest['initial'];
type Station = NonNullable<NonNullable<Initial['conditions']>['stations']>[string];
type Event = NonNullable<TransientRequest['events']>[number];
type Series = NonNullable<TransientRequest['boundary_profiles']['mass_injection_kg_s']>[string];
type Point = Series['points'][number];
export type PlanDay = GasDay & { finalOffset?: string };
export type Model = Pick<TransientRequest, 'preset' | 'model_options' | 'solver_options' | 'closure'>;

type EstimatedOrigin = {
  decision_utc: string;
  processed_utc: string;
  valid_through_utc: string;
  pressure_age_ms: number;
  confidence: 'eligible' | 'degraded';
  d04_cycle_sha256: string;
  d07_journal_sha256: string;
  d07_replay_sha256: string;
  observations_sha256: string;
};
export type InitialFile = {
  network_sha256: string;
  time_utc: string;
  source: string;
  initial: Initial;
  model: Model;
} & ({ schema_version: 'gazflow-plan-initial/v1'; estimation?: never }
  | { schema_version: 'gazflow-plan-initial/d08-v1'; estimation: EstimatedOrigin });
export type NominationFile = {
  schema_version: 'gazflow-plan-nomination/v1';
  id: string;
  source: string;
  from_utc: string;
  until_utc: string;
  issued_at_utc?: string;
  mass_profiles_kg_s: Record<string, Point[]>;
};
export type ForecastFile = {
  schema_version: 'gazflow-plan-forecast/d03-v1';
  id: string;
  source: string;
  network_sha256: string;
  issued_at_utc: string;
  nodes: Record<string, {
    series: string;
    method: string;
    allocation_fraction: number;
    pcs_0c_mj_per_kg: number;
    slots: { start_utc: string; prediction_mwh_pcs_0c: number; last_input_receipt_utc: string }[];
  }>;
};
type CostInput = NonNullable<TransientRequest['transport_cost']>;
type Audit = Extract<NonNullable<TransientRequest['delivery_audit']>, { injection_nodes: string[] }>;
type CostCharges = Pick<CostInput, 'electricity_energy_j' | 'operating_cost_eur'>;
export type ChargesFile = CostCharges & { schema_version: 'gazflow-plan-charges/v1'; source: string };
export type CostFile = {
  schema_version: 'gazflow-plan-cost/v1';
  source: string;
  delivery_audit: Audit;
  transport_cost: CostInput;
};
export type Change = { time_s: number; station: string; control: Station };
export type Outage = { element: string; from_s: number; until_s: number };
export type Variant = {
  id: string;
  label: string;
  source: string;
  nomination?: NominationFile;
  charges?: ChargesFile;
  commands: Change[];
  outages: Outage[];
};
export type Plan = {
  schema_version: 'gazflow-transport-plan/v1';
  network_id: string;
  network_sha256: string;
  day: PlanDay;
  cut_s: number;
  initial: InitialFile;
  nominations: [NominationFile, NominationFile];
  forecast?: ForecastFile;
  useD03ForNominatedNodes?: boolean;
  cost?: CostFile;
  commands: Change[];
  outages: Outage[];
  variants: Variant[];
};

type Node = Network['nodes'][number];
type Edge = Network['edges'][number];
const utcPattern = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/;
const shortId = /^[a-zA-Z0-9._-]{1,48}$/;
const numeric = (value: unknown): value is number => typeof value === 'number' && Number.isFinite(value);

function fail(message: string): never { throw new Error(message); }
function text(input: unknown, label: string): string {
  return typeof input === 'string' && input.trim().length && !/\p{Cc}/u.test(input) ? input.trim() : fail(`${label} : texte non vide attendu.`);
}
function object(input: unknown, label: string): Record<string, unknown> {
  return input !== null && typeof input === 'object' && !Array.isArray(input) ? input as Record<string, unknown>
    : fail(`${label} : objet attendu.`);
}
function utc(input: unknown): number {
  const value = typeof input === 'string' && utcPattern.test(input) ? new Date(input) : new Date(NaN);
  if (!Number.isFinite(value.getTime()) || value.toISOString().replace('.000Z', 'Z') !== input) {
    return fail('Instant UTC canonique valide attendu au format AAAA-MM-JJThh:mm:ssZ.');
  }
  return value.getTime() / 1000;
}
function utcMilliseconds(input: string): number {
  // D04 can date the last admissible instant between two seconds.
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{3})?Z$/.test(input)) fail('Instant D08 invalide.');
  const parsed = new Date(input);
  if (!Number.isFinite(parsed.getTime()) || ![parsed.toISOString(), parsed.toISOString().replace('.000Z', 'Z')].includes(input)) {
    fail('Instant D08 invalide.');
  }
  return parsed.getTime();
}

function sha(value: unknown, label: string) {
  const fingerprint = text(value, label);
  if (!/^[a-f0-9]{64}$/.test(fingerprint)) fail(`${label} : empreinte SHA-256 invalide.`);
  return fingerprint;
}

function readEstimatedOrigin(value: unknown, startingUtc: string): EstimatedOrigin {
  const origin = object(value, 'Origine de l’estimation D08');
  const decision_utc = text(origin.decision_utc, 'Instant de décision D08');
  const processed_utc = text(origin.processed_utc, 'Publication D04');
  const valid_through_utc = text(origin.valid_through_utc, 'Validité D04');
  const start = utc(startingUtc) * 1000;
  const decision = utc(decision_utc) * 1000;
  const processed = utcMilliseconds(processed_utc);
  const validThrough = utcMilliseconds(valid_through_utc);
  const age = origin.pressure_age_ms;
  const confidence = origin.confidence;
  if (typeof age !== 'number' || !Number.isSafeInteger(age) || age < 0
    || (confidence !== 'eligible' && confidence !== 'degraded')) fail('Fraîcheur ou confiance D04 invalide.');
  if (processed < start || processed > decision || decision > validThrough || age + decision - start > 60_000) {
    fail('État estimé périmé ou publié après la décision.');
  }
  return { decision_utc, processed_utc, valid_through_utc, pressure_age_ms: age, confidence,
    d04_cycle_sha256: sha(origin.d04_cycle_sha256, 'Cycle D04'),
    d07_journal_sha256: sha(origin.d07_journal_sha256, 'Journal D07'),
    d07_replay_sha256: sha(origin.d07_replay_sha256, 'Rejeu D07'),
    observations_sha256: sha(origin.observations_sha256, 'Observations D07') };
}

export function twoGasDays(day: PlanDay) {
  const first = gasDayPeriod(day);
  const nextDate = gasDayBounds(day).end.slice(0, 10);
  const second = gasDayPeriod({ ...day, date: nextDate, startOffset: day.endOffset, endOffset: day.finalOffset });
  return { start: first.startSeconds, boundary: second.startSeconds, end: second.startSeconds + second.duration,
    day1: first.duration, day2: second.duration, duration: first.duration + second.duration, origin: first.origin };
}
export function utcText(seconds: number) {
  return new Date(seconds * 1000).toISOString().replace('.000Z', 'Z');
}

export function readInitial(value: unknown): InitialFile {
  const file = object(value, 'État daté');
  if (file.schema_version !== 'gazflow-plan-initial/v1' && file.schema_version !== 'gazflow-plan-initial/d08-v1') fail('Version d’état daté inconnue.');
  const network_sha256 = sha(file.network_sha256, 'Empreinte réseau');
  const time_utc = text(file.time_utc, 'Date de l’état');
  utc(time_utc);
  const initial = object(file.initial, 'État complet');
  if (initial.method !== 'supplied' && initial.method !== 'steady') fail('Choisir un état fourni complet ou une reconstruction stationnaire déclarée.');
  if (initial.method === 'supplied') {
    object(initial.pressure_pa_abs, 'Pressions de l’état fourni');
    object(initial.pipe_profiles, 'Profils de conduite');
  } else if (Object.hasOwn(initial, 'pressure_pa_abs') || Object.hasOwn(initial, 'pipe_profiles')) {
    fail('La reconstruction stationnaire accepte uniquement des conditions de frontière.');
  }
  const conditions = object(initial.conditions, 'Frontières de l’état daté');
  if (conditions.normal_volume_flow != null) fail('Le plan utilise des frontières en pression absolue ou en débit massique.');
  const model = object(file.model, 'Modèle de calcul');
  if (Object.keys(model).some(key => !['preset', 'model_options', 'solver_options', 'closure'].includes(key))) {
    fail('Le modèle ne peut contenir que le préréglage ou les options explicites du solveur.');
  }
  const usesPreset = typeof model.preset === 'string' && model.preset.trim().length > 0;
  const explicit = ['model_options', 'solver_options', 'closure'].every(key => model[key] != null);
  if (usesPreset === explicit || (usesPreset && Object.keys(model).length !== 1)) fail('Fournir un préréglage seul ou les trois options explicites du modèle.');
  const opts = model.model_options as Model['model_options'];
  const closure = model.closure as Model['closure'];
  if (initial.method === 'supplied' && (opts?.quality || opts?.thermal || closure?.quality || closure?.thermal)) {
    fail('Le solveur exige une initialisation stationnaire traçable pour la qualité ou le couplage thermique.');
  }
  const state = {
    network_sha256, time_utc, source: text(file.source, 'Source de l’état'),
    initial: initial as Initial, model: model as Model,
  };
  if (file.schema_version === 'gazflow-plan-initial/d08-v1') {
    if (initial.method !== 'supplied') fail('L’état D08 requiert les profils effectivement reconstruits par D04.');
    return { ...state, schema_version: file.schema_version, estimation: readEstimatedOrigin(file.estimation, time_utc) };
  }
  return { ...state, schema_version: 'gazflow-plan-initial/v1' };
}

export function readForecast(value: unknown): ForecastFile {
  const file = object(value, 'Prévision D03');
  if (file.schema_version !== 'gazflow-plan-forecast/d03-v1') fail('Version de prévision D03 inconnue.');
  const id = text(file.id, 'Identifiant de prévision');
  if (!shortId.test(id)) fail('Identifiant de prévision attendu sur 48 caractères ASCII au plus.');
  const network_sha256 = text(file.network_sha256, 'Empreinte réseau de la prévision');
  if (!/^[a-f0-9]{64}$/.test(network_sha256)) fail('Empreinte SHA-256 du réseau de prévision invalide.');
  const issued_at_utc = text(file.issued_at_utc, 'Émission de la prévision');
  const issued = utc(issued_at_utc);
  const entries = Object.entries(object(file.nodes, 'Affectations de la prévision'));
  if (!entries.length) fail('La prévision doit couvrir au moins un nœud.');
  const shares = new Map<string, number>();
  const nodes = Object.fromEntries(entries.map(([node, raw]) => {
    const row = object(raw, `Prévision de ${node}`);
    const series = text(row.series, 'Série de prévision');
    const method = text(row.method, 'Méthode de prévision');
    if (!['persistence', 'same_hour', 'previous_week', 'calendar_residual'].includes(method)) fail('Méthode D03 inconnue.');
    const share = row.allocation_fraction;
    const pcs = row.pcs_0c_mj_per_kg;
    if (!numeric(share) || share <= 0 || share > 1 || !numeric(pcs) || pcs <= 0) fail(`Affectation ou PCS à 0 °C invalide pour ${node}.`);
    const combined = (shares.get(series) ?? 0) + share;
    if (combined > 1 + Number.EPSILON) fail(`Les affectations de la série ${series} dépassent 100 %.`);
    shares.set(series, combined);
    if (!Array.isArray(row.slots) || !row.slots.length) fail(`Aucun créneau de prévision pour ${node}.`);
    const slots = row.slots.map(rawSlot => {
      const slot = object(rawSlot, `Créneau de ${node}`);
      const start_utc = text(slot.start_utc, 'Début du créneau');
      const last_input_receipt_utc = text(slot.last_input_receipt_utc, 'Dernière réception utilisée');
      if (utc(last_input_receipt_utc) > issued || utc(start_utc) < issued) {
        fail(`Prévision de ${node} incompatible avec son instant d’émission.`);
      }
      const energy = nonnegative(slot.prediction_mwh_pcs_0c, `Énergie prévue de ${node}`);
      if (!Number.isFinite(energy * share / pcs)) fail(`Conversion PCS hors domaine numérique pour ${node}.`);
      return { start_utc, prediction_mwh_pcs_0c: energy, last_input_receipt_utc };
    });
    if (slots.some((slot, index) => index > 0 && utc(slot.start_utc) !== utc(slots[index - 1].start_utc) + 3600)) {
      fail(`La prévision doit fournir des créneaux horaires contigus pour ${node}.`);
    }
    return [node, { series, method, allocation_fraction: share, pcs_0c_mj_per_kg: pcs, slots }];
  }));
  return { schema_version: 'gazflow-plan-forecast/d03-v1', id, source: text(file.source, 'Source de la prévision'),
    network_sha256, issued_at_utc, nodes };
}

function nonnegative(value: unknown, label: string) {
  if (!numeric(value) || value < 0) fail(`${label} : nombre fini positif ou nul attendu.`);
  return value;
}

function readCharges(value: Record<string, unknown>): CostCharges {
  return {
    electricity_energy_j: nonnegative(value.electricity_energy_j, 'Électricité en joules'),
    operating_cost_eur: nonnegative(value.operating_cost_eur, 'Charges d’exploitation en euros'),
  };
}

export function readChargesFile(value: unknown): ChargesFile {
  const file = object(value, 'Charges de variante');
  if (file.schema_version !== 'gazflow-plan-charges/v1') fail('Version de charges de variante inconnue.');
  return { schema_version: 'gazflow-plan-charges/v1', source: text(file.source, 'Source des charges'), ...readCharges(file) };
}

function identifiers(value: unknown, label: string): string[] {
  if (!Array.isArray(value) || value.some(id => typeof id !== 'string' || !id.trim()) || new Set(value).size !== value.length) {
    fail(`${label} : liste d’identifiants distincts attendue.`);
  }
  return value as string[];
}

function auditLimits(raw: Record<string, unknown>) {
  return Object.fromEntries(Object.entries(raw).map(([id, value]) => {
    const limits = object(value, `Limites d’hydrogène pour ${id}`);
    const limit = (bound: unknown) => {
      if (bound == null) return null;
      const parsed = nonnegative(bound, `Limite d’hydrogène pour ${id}`);
      if (parsed > 1) fail(`Fraction molaire d’hydrogène supérieure à un pour ${id}.`);
      return parsed;
    };
    const min = limit(limits.minimum_hydrogen_mole_fraction);
    const max = limit(limits.maximum_hydrogen_mole_fraction);
    if (min != null && max != null && min > max) fail(`Bornes d’hydrogène inversées pour ${id}.`);
    return [id, { minimum_hydrogen_mole_fraction: min, maximum_hydrogen_mole_fraction: max }];
  }));
}

export function readCostFile(value: unknown): CostFile {
  const file = object(value, 'Hypothèses de coût C09');
  if (file.schema_version !== 'gazflow-plan-cost/v1') fail('Version d’hypothèses de coût C09 inconnue.');
  const audit = object(file.delivery_audit, 'Audit des livraisons');
  const cost = object(file.transport_cost, 'Valorisation du transport');
  if (cost.rule !== 'source_mass_v1') fail('Règle C09 source_mass_v1 requise.');
  const injections = identifiers(audit.injection_nodes, 'Nœuds d’injection suivis');
  const deliveries = auditLimits(object(audit.delivery_nodes, 'Nœuds de livraison et de perte suivis'));
  const mixing = audit.mixing_nodes == null ? {} : auditLimits(object(audit.mixing_nodes, 'Nœuds de mélange suivis'));
  if (!injections.length || !Object.keys(deliveries).length) fail('Déclarer au moins une injection et un retrait pour l’audit C09.');
  const purchases = object(cost.purchase_eur_per_kg, 'Prix d’achat par origine');
  const losses = identifiers(cost.loss_nodes, 'Pertes suivies');
  if (injections.length !== Object.keys(purchases).length || injections.some(id => !Object.hasOwn(purchases, id))) {
    fail('Un prix d’achat est requis pour chaque origine suivie.');
  }
  if (losses.some(id => !Object.hasOwn(deliveries, id))) fail('Chaque perte doit être suivie parmi les retraits.');
  return {
    schema_version: 'gazflow-plan-cost/v1', source: text(file.source, 'Source des coûts'),
    delivery_audit: { injection_nodes: injections, delivery_nodes: deliveries, mixing_nodes: mixing },
    transport_cost: {
      rule: 'source_mass_v1', opening_stock_eur_per_kg: nonnegative(cost.opening_stock_eur_per_kg, 'Prix du stock initial'),
      purchase_eur_per_kg: Object.fromEntries(injections.map(id => [id, nonnegative(purchases[id], `Prix d’achat de ${id}`)])),
      loss_nodes: losses, electricity_eur_per_mwh: nonnegative(cost.electricity_eur_per_mwh, 'Prix de l’électricité'),
      ...readCharges(cost),
    },
  };
}

export function readNomination(value: unknown): NominationFile {
  const file = object(value, 'Nomination');
  if (file.schema_version !== 'gazflow-plan-nomination/v1') fail('Version de nomination inconnue.');
  const id = text(file.id, 'Identifiant de nomination');
  if (!shortId.test(id)) fail('Identifiant de nomination attendu sur 48 caractères ASCII au plus.');
  const from_utc = text(file.from_utc, 'Début de nomination');
  const until_utc = text(file.until_utc, 'Fin de nomination');
  const issued_at_utc = file.issued_at_utc == null ? undefined : text(file.issued_at_utc, 'Émission de la nomination');
  if (issued_at_utc) utc(issued_at_utc);
  const duration = utc(until_utc) - utc(from_utc);
  if (duration <= 0) fail('La fenêtre de nomination doit couvrir une durée positive.');
  const profiles = Object.entries(object(file.mass_profiles_kg_s, 'Profils de nomination'));
  if (!profiles.length) fail('La nomination doit fournir au moins un profil massique.');
  const mass_profiles_kg_s = Object.fromEntries(profiles.map(([node, values]) => {
    if (!Array.isArray(values) || !values.length) fail(`Le profil de ${node} est vide.`);
    const points = values.map(value => {
      const row = object(value, `Consigne de ${node}`);
      if (!numeric(row.time_s) || !numeric(row.value) || row.time_s < 0 || row.time_s >= duration) {
        fail(`Valeur ou instant hors fenêtre pour ${node}.`);
      }
      return { time_s: row.time_s, value: row.value };
    });
    if (points[0].time_s !== 0 || points.some((point, index) => index > 0 && point.time_s <= points[index - 1].time_s)) {
      fail(`Le profil de ${node} commence à 0 s, avec des instants strictement croissants.`);
    }
    return [node, points];
  }));
  return { schema_version: 'gazflow-plan-nomination/v1', id, source: text(file.source, 'Source de la nomination'),
    from_utc, until_utc, issued_at_utc, mass_profiles_kg_s };
}

function checkInitial(file: InitialFile, document: NetworkDocument) {
  if (file.network_sha256 !== document.network_sha256) fail('L’état fourni a été construit sur une autre révision du réseau.');
  const network = document.network;
  const state = file.initial;
  for (const [id, pressure] of Object.entries(state.conditions?.pressure_pa_abs ?? {})) {
    const node = network.nodes.find(item => item.id === id);
    if (!node || !numeric(pressure) || pressure <= 0) fail(`Pression absolue de frontière invalide pour ${id}.`);
    const limits = node.pressure_bounds_pa_abs;
    if ((limits?.min != null && pressure < limits.min) || (limits?.max != null && pressure > limits.max)) {
      fail(`Pression de frontière hors capacité déclarée pour ${id}.`);
    }
    if (state.method === 'supplied' && pressure !== state.pressure_pa_abs[id]) {
      fail(`Frontière et état fourni incohérents pour la pression de ${id}.`);
    }
  }
  if (state.method !== 'supplied') return;
  const pipeEntries = network.edges.filter(edge => edge.kind === 'pipe');
  if (Object.keys(state.pressure_pa_abs).length !== network.nodes.length
    || Object.keys(state.pipe_profiles).length !== pipeEntries.length
    || network.nodes.some(node => !numeric(state.pressure_pa_abs[node.id]) || state.pressure_pa_abs[node.id] <= 0)) {
    fail('L’état doit fournir la pression absolue de chaque nœud et le profil de chaque conduite.');
  }
  for (const pipe of pipeEntries) {
    const points = state.pipe_profiles[pipe.id];
    if (!Array.isArray(points) || points.length < 2 || points[0].position_m !== 0 || points.at(-1)?.position_m !== pipe.length_m
      || points.some((point, i) => !numeric(point.position_m) || !numeric(point.mass_flow_kg_s)
        || !numeric(point.pressure_pa_abs) || point.pressure_pa_abs <= 0
        || (i > 0 && point.position_m <= points[i - 1].position_m))) {
      fail(`Profil complet invalide pour la conduite ${pipe.id}.`);
    }
    const matches = (value: number, anchor: number) => Math.abs(value - anchor) <= 1e-10 * anchor;
    if (!matches(points[0].pressure_pa_abs, state.pressure_pa_abs[pipe.from])
      || !matches(points.at(-1)!.pressure_pa_abs, state.pressure_pa_abs[pipe.to])) {
      fail(`Pressions aux extrémités incohérentes pour la conduite ${pipe.id}.`);
    }
  }
}

function at(points: Point[], time: number): number {
  return points.findLast(point => point.time_s <= time)!.value;
}

function planProfiles(plan: Plan, document: NetworkDocument, variant?: Variant) {
  const calendar = twoGasDays(plan.day);
  const [first, second] = plan.nominations.map(readNomination) as [NominationFile, NominationFile];
  for (const [nomination, from, until] of [[first, calendar.start, calendar.boundary], [second, calendar.boundary, calendar.end]] as const) {
    if (utc(nomination.from_utc) !== from || utc(nomination.until_utc) !== until) {
      fail(`La nomination ${nomination.id} ne couvre pas exactement sa journée physique.`);
    }
  }
  const nominations = [first, second];
  const physicalNodes = new Map(document.network.nodes.map(node => [node.id, node]));
  const forecast = plan.forecast == null ? undefined : readForecast(plan.forecast);
  const estimation = plan.initial.estimation;
  if (plan.useD03ForNominatedNodes && (!forecast || !estimation)) fail('La substitution D03 requiert un état D08 et une prévision datée.');
  if (nominations.some(file => file.issued_at_utc ? utc(file.issued_at_utc) > calendar.start : !!estimation)) {
    fail('Les nominations de référence doivent être émises au plus tard au début de J. D08 exige cette date.');
  }
  if (forecast) {
    if (forecast.network_sha256 !== document.network_sha256) fail('La prévision a été affectée à une autre révision du réseau.');
    if (utc(forecast.issued_at_utc) > calendar.start) fail('La prévision doit être émise au plus tard au début de J.');
    const forecastUsed = new Set<string>();
    for (const [id, profile] of Object.entries(forecast.nodes)) {
      if (physicalNodes.get(id)?.kind !== 'exit') fail(`Un nœud de sortie du réseau est requis pour la prévision de ${id}.`);
      if (utc(profile.slots[0].start_utc) !== calendar.start || utc(profile.slots.at(-1)!.start_utc) + 3600 !== calendar.end
        || (calendar.boundary - calendar.start) % 3600 !== 0) {
        fail(`La prévision horaire de ${id} doit couvrir exactement J et J+1, sans créneau à cheval sur la limite.`);
      }
      for (const nomination of nominations) {
        if (!plan.useD03ForNominatedNodes && Object.hasOwn(nomination.mass_profiles_kg_s, id)) continue;
        const from = utc(nomination.from_utc);
        const until = utc(nomination.until_utc);
        const points = profile.slots.map(slot => ({
          time_s: utc(slot.start_utc) - from,
          // 1 MWh = 3 600 MJ et un créneau dure 3 600 s.
          value: -(slot.prediction_mwh_pcs_0c * profile.allocation_fraction / profile.pcs_0c_mj_per_kg),
        })).filter(point => point.time_s >= 0 && point.time_s < until - from);
        Object.defineProperty(nomination.mass_profiles_kg_s, id, { value: points, enumerable: true });
        forecastUsed.add(id);
      }
    }
    if (!forecastUsed.size) fail('Les deux nominations couvrent déjà tous les nœuds de la prévision D03.');
  }
  const nodes = Object.keys(first.mass_profiles_kg_s).sort();
  if (Object.keys(second.mass_profiles_kg_s).length !== nodes.length
    || nodes.some(id => !Object.hasOwn(second.mass_profiles_kg_s, id))) fail('J et J+1 doivent couvrir les mêmes nœuds après application de la prévision.');
  const checkRates = (nomination: NominationFile) => {
    for (const [id, points] of Object.entries(nomination.mass_profiles_kg_s)) {
      const node = physicalNodes.get(id);
      if (!node) fail(`Nœud de nomination inconnu : ${id}.`);
      if (Object.hasOwn(plan.initial.initial.conditions?.pressure_pa_abs ?? {}, id)) {
        fail(`Pression et débit sont imposés ensemble sur ${id}.`);
      }
      const limits = node.mass_flow_bounds_kg_s;
      if (points.some(point => (limits?.min != null && point.value < limits.min)
        || (limits?.max != null && point.value > limits.max))) {
        fail(`Capacité massique déclarée dépassée sur ${id} dans la nomination ${nomination.id}.`);
      }
    }
  };
  checkRates(first);
  checkRates(second);
  const revised = variant?.nomination && readNomination(variant.nomination);
  let replacementEnd = 0;
  if (revised) {
    if (estimation && (!revised.issued_at_utc || utc(revised.issued_at_utc) > utc(estimation.decision_utc))) {
      fail('La renomination doit être disponible à l’instant de décision D08.');
    }
    if (!estimation && revised.issued_at_utc && utc(revised.issued_at_utc) > calendar.start + plan.cut_s) {
      fail('La renomination doit être disponible à la coupure.');
    }
    replacementEnd = utc(revised.until_utc) - calendar.start;
    if (utc(revised.from_utc) !== calendar.start + plan.cut_s || replacementEnd > calendar.duration) {
      fail(`La renomination ${revised.id} doit débuter à la coupure et finir dans l’horizon.`);
    }
    if (Object.keys(revised.mass_profiles_kg_s).some(id => !nodes.includes(id))) fail('La renomination doit viser des nœuds de frontière du plan de référence.');
    checkRates(revised);
  }
  return Object.fromEntries(nodes.map(id => {
    const points: Point[] = [
      ...first.mass_profiles_kg_s[id],
      ...second.mass_profiles_kg_s[id].map(point => ({ ...point, time_s: point.time_s + calendar.day1 })),
    ];
    const initial = plan.initial.initial.conditions?.mass_injection_kg_s?.[id];
    if (initial !== points[0].value) fail(`Consigne initiale et état daté incohérents pour le débit de ${id}.`);
    const replacement = revised && Object.hasOwn(revised.mass_profiles_kg_s, id) ? revised.mass_profiles_kg_s[id] : undefined;
    if (replacement && plan.cut_s === 0 && replacement[0].value !== initial) {
      fail(`La renomination à 0 s doit conserver le débit de l’état fourni pour ${id}.`);
    }
    const resumed = replacement && replacementEnd < calendar.duration ? [{ time_s: replacementEnd, value: at(points, replacementEnd) }] : [];
    return [id, { interpolation: 'step', points: replacement ? [
      ...points.filter(point => point.time_s < plan.cut_s),
      ...replacement.map(point => ({ time_s: plan.cut_s + point.time_s, value: point.value })),
      ...resumed, ...points.filter(point => point.time_s > replacementEnd),
    ] : points } satisfies Series];
  }));
}

function eventsFor(plan: Plan, document: NetworkDocument, duration: number, variant?: Variant): Event[] {
  const edges = new Map(document.network.edges.map(edge => [edge.id, edge]));
  function validateTime(time: number, floor: number) {
    if (!Number.isInteger(time) || time < floor || time >= duration) fail('La commande doit être définie à la seconde, dans le futur modifiable et avant la fin de J+1.');
  }

  const changes = new Map<string, Change>();
  function addChanges(input: Change[], floor: number, replace: boolean) {
    const seen = new Set<string>();
    for (const row of input) {
      validateTime(row.time_s, floor);
      const edge = edges.get(row.station);
      if (edge?.kind !== 'compressor_station') fail(`Commande sur une station inconnue : ${row.station}.`);
      const control = row.control;
      if (control.command === 'in_service' && !edge.equipment?.configurations.some(config => config.id === control.configuration_id)) {
        fail(`Configuration ${control.configuration_id} inconnue pour ${row.station}.`);
      }
      validateSetpoint(control, edge);
      const key = JSON.stringify([row.station, row.time_s]);
      if (seen.has(key) || (!replace && changes.has(key))) fail(`Deux commandes simultanées pour ${row.station}.`);
      seen.add(key);
      changes.set(key, row);
    }
  }
  addChanges(plan.commands, 0, false);
  addChanges(variant?.commands ?? [], plan.cut_s, true);
  const commands = [...changes.values()].sort((a, b) => a.time_s - b.time_s);

  const outages = new Map<string, Outage[]>();
  function addOutages(input: Outage[], floor: number) {
    for (const row of input) {
      validateTime(row.from_s, floor);
      if (!Number.isInteger(row.until_s) || row.until_s <= row.from_s || row.until_s > duration) fail('Durée d’indisponibilité invalide.');
      const edge = edges.get(row.element);
      if (!edge || edge.kind === 'pipe') fail(`Utiliser un organe manœuvrable pour l’indisponibilité de ${row.element}.`);
      const known = outages.get(row.element) ?? [];
      if (known.some(other => row.from_s <= other.until_s && other.from_s <= row.until_s)) {
        fail(`Indisponibilités contiguës ou superposées sur ${row.element}.`);
      }
      if (commands.some(command => command.station === row.element && command.time_s >= row.from_s && command.time_s <= row.until_s)) {
        fail(`Commande de station incompatible avec l’indisponibilité de ${row.element}.`);
      }
      known.push(row);
      outages.set(row.element, known);
    }
  }
  addOutages(plan.outages, 0);
  addOutages(variant?.outages ?? [], plan.cut_s);
  const events: Event[] = commands.map(row => ({ time_s: row.time_s, element_id: row.station, action: 'station', control: row.control }));
  for (const [element, windows] of outages) for (const row of windows) {
    events.push({ time_s: row.from_s, element_id: element, action: 'close' });
    if (row.until_s < duration) {
      const prior = commands.findLast(command => command.station === element && command.time_s < row.from_s);
      const control = prior?.control ?? plan.initial.initial.conditions?.stations?.[element];
      events.push(control ? { time_s: row.until_s, element_id: element, action: 'station', control }
        : { time_s: row.until_s, element_id: element, action: 'open' });
    }
  }
  return events.sort((a, b) => a.time_s - b.time_s || a.element_id.localeCompare(b.element_id));
}

function validateSetpoint(control: Station, edge: Extract<Edge, { kind: 'compressor_station' }>) {
  if (control.command !== 'in_service' && control.command !== 'simplified') return;
  const point = control.setpoint;
  if (!numeric(point.value)) fail(`Consigne numérique requise pour ${edge.id}.`);
  if (point.quantity === 'outlet_pressure_pa_abs' && (point.value <= 0
      || (edge.limits?.outlet_max_pressure_pa_abs != null && point.value > edge.limits.outlet_max_pressure_pa_abs))) {
    fail(`Consigne de pression aval hors limite déclarée pour ${edge.id}.`);
  }
  if (point.quantity === 'inlet_pressure_pa_abs' && (point.value <= 0
      || (edge.limits?.inlet_min_pressure_pa_abs != null && point.value < edge.limits.inlet_min_pressure_pa_abs))) {
    fail(`Consigne de pression amont hors limite déclarée pour ${edge.id}.`);
  }
  if (point.quantity === 'inlet_mass_flow_kg_s' && (point.value < 0
      || (edge.mass_flow_bounds_kg_s?.min != null && point.value < edge.mass_flow_bounds_kg_s.min)
      || (edge.mass_flow_bounds_kg_s?.max != null && point.value > edge.mass_flow_bounds_kg_s.max))) {
    fail(`Consigne de débit hors capacité déclarée pour ${edge.id}.`);
  }
  if (point.quantity === 'pressure_ratio' && point.value < 1) fail(`Rapport de compression inférieur à un pour ${edge.id}.`);
}

function validateAnchors(
  network: Network, pressures: NonNullable<Initial['conditions']>['pressure_pa_abs'],
  closures: string[], events: Event[],
) {
  const closed = new Set(closures);
  const check = (time: number) => {
    const neighbors = new Map(network.nodes.map(node => [node.id, [] as Node['id'][]]));
    for (const edge of network.edges) if (!closed.has(edge.id)) {
      neighbors.get(edge.from)!.push(edge.to);
      neighbors.get(edge.to)!.push(edge.from);
    }
    const visited = new Set<string>();
    for (const node of network.nodes) {
      if (visited.has(node.id)) continue;
      const visit = [node.id];
      visited.add(node.id);
      for (let cursor = 0; cursor < visit.length; cursor++) for (const next of neighbors.get(visit[cursor]) ?? []) {
        if (!visited.has(next)) { visited.add(next); visit.push(next); }
      }
      if (!visit.some(id => Object.hasOwn(pressures ?? {}, id))) fail(`Composante sans pression imposée à ${time} s : ${node.id}.`);
    }
  };
  check(0);
  for (let i = 0; i < events.length;) {
    const time = events[i].time_s;
    do {
      const event = events[i++];
      if (event.action === 'close') closed.add(event.element_id);
      else closed.delete(event.element_id);
    } while (events[i]?.time_s === time);
    check(time);
  }
}

export function planRequest(plan: Plan, document: NetworkDocument, variant?: Variant): TransientRequest {
  if (plan.network_id !== document.network_id || plan.network_sha256 !== document.network_sha256) {
    fail('Le plan doit être calculé sur sa révision réseau déclarée.');
  }
  const state = readInitial(plan.initial);
  const calendar = twoGasDays(plan.day);
  if (utc(state.time_utc) !== calendar.start) fail('L’état doit être daté exactement au début physique de J.');
  if (!Number.isInteger(plan.cut_s) || plan.cut_s < 0 || plan.cut_s >= calendar.duration) fail('La coupure doit être située à la seconde dans J ou J+1.');
  if (state.estimation && utc(state.estimation.decision_utc) > calendar.start + plan.cut_s) {
    fail('La coupure D08 doit être postérieure ou égale à l’instant de décision.');
  }
  checkInitial(state, document);
  const profiles = planProfiles(plan, document, variant);
  const events = eventsFor(plan, document, calendar.duration, variant);
  validateAnchors(document.network, state.initial.conditions?.pressure_pa_abs, state.initial.conditions?.closed_elements ?? [], events);
  const origin = variant ? text(variant.source, 'Origine du changement') : 'plan de référence';
  if (origin.length > 64) fail('Résumer l’origine du changement en 64 caractères au plus.');
  const nominations = plan.nominations.map(file => file.id);
  if (variant?.nomination) nominations.push(variant.nomination.id);
  const forecast = plan.forecast ? ` · D03 ${plan.forecast.id}` : '';
  const source = state.estimation ? 'D08' : `C10 ${plan.day.zone} · nominations ${nominations.join(', ')}${forecast} · ${origin}`;
  if ([...source].length > 256) fail('Les références et la provenance excèdent la capacité du dossier.');
  const grid = new Set([calendar.day1, plan.cut_s]);
  for (let time = 3600; time < calendar.duration; time += 3600) grid.add(time);
  const costing = planCost(plan, document, profiles, variant);
  return {
    ...state.model, network_id: document.network_id, delivery: 'batch', initial: state.initial, duration_s: calendar.duration,
    calendar_origin: { start_utc: calendar.origin.start_utc, source },
    boundary_profiles: { mass_injection_kg_s: profiles }, events, ...costing, output_mode: 'requested',
    output_times_s: [...grid].filter(time => time > 0).sort((a, b) => a - b),
  };
}

export function canonicalJson(input: unknown): string {
  return JSON.stringify(input, (_key, value: unknown) => {
    if (value === null || typeof value !== 'object' || Array.isArray(value)) return value;
    return Object.fromEntries(Object.entries(value).sort(([first], [second]) => first < second ? -1 : Number(first > second)));
  });
}

export async function versionedPlanRequest(plan: Plan, document: NetworkDocument, variant?: Variant): Promise<TransientRequest> {
  const request = planRequest(plan, document, variant);
  if (!request.calendar_origin) return request;
  const bytes = new TextEncoder().encode(canonicalJson({ plan, selected_variant: variant?.id ?? null }));
  const sha256 = await crypto.subtle.digest('SHA-256', bytes);
  const hash = [...new Uint8Array(sha256)].map(byte => byte.toString(16).padStart(2, '0')).join('');
  const suffix = ` · SHA-256 ${hash}`;
  const prefix = [...request.calendar_origin.source].slice(0, 256 - suffix.length).join('').trimEnd();
  const source = plan.initial.estimation ? `D08 · ${hash}` : prefix + suffix;
  return { ...request, calendar_origin: { ...request.calendar_origin, source } };
}

export async function restorePlanExecutions(plan: Plan, entries: readonly unknown[], document: NetworkDocument) {
  if (!entries.length) return [];
  if (entries.length !== 1 + plan.variants.length) fail('Le dossier doit référencer la référence puis chacune de ses variantes.');
  const distinct = new Set<string>();
  return Promise.all(entries.map(async (raw, index) => {
    const entry = object(raw, 'Calcul déclaré dans le dossier');
    const variant = index === 0 ? undefined : plan.variants[index - 1];
    const { id, input_sha256, decisionRunId } = entry;
    if (entry.variantId !== variant?.id || typeof id !== 'string'
        || !/^[a-zA-Z0-9_-]{1,80}$/.test(id) || distinct.has(id)
        || (input_sha256 != null && (typeof input_sha256 !== 'string' || !/^[a-f0-9]{64}$/.test(input_sha256)))) {
      fail('Identifiant ou ordre des calculs incohérent dans le dossier.');
    }
    distinct.add(id);
    const declared = canonicalJson(entry.request);
    let request = await versionedPlanRequest(plan, document, variant);
    const boundToPlan = declared === canonicalJson(request);
    if (!boundToPlan) {
      if (plan.initial.estimation) fail('La requête du calcul déclaré diffère du plan gelé.');
      request = planRequest(plan, document, variant);
      if (declared !== canonicalJson(request)) fail('La requête du calcul déclaré diffère du plan gelé.');
    }
    // Imported execution data only identifies what to reread. Results come from the server.
    return {
      id,
      label: variant?.label.trim() || (variant ? 'Variante' : 'Référence'),
      variantId: variant?.id,
      request,
      state: 'pending' as const,
      input_sha256: typeof input_sha256 === 'string' ? input_sha256 : undefined,
      decisionRunId: typeof decisionRunId === 'string' && /^transient-[a-zA-Z0-9_-]{1,70}$/.test(decisionRunId)
        ? decisionRunId : undefined,
      boundToPlan,
      fromDossier: true,
      decisionVerified: false,
    };
  }));
}

function planCost(plan: Plan, document: NetworkDocument, profiles: Record<string, Series>, variant?: Variant) {
  if (plan.cost == null) {
    if (variant?.charges != null) fail('Des hypothèses de coût C09 sont nécessaires pour charger des charges de variante.');
    return {};
  }
  const cost = readCostFile(plan.cost);
  if (plan.initial.initial.method !== 'steady' || plan.initial.model.model_options?.quality !== true
    || !plan.initial.model.closure?.quality) {
    fail('Le coût C09 requiert un état daté stationnaire avec suivi explicite de la composition.');
  }
  const audit = cost.delivery_audit;
  const nodes = new Map(document.network.nodes.map(node => [node.id, node.kind]));
  if (audit.injection_nodes.some(id => !nodes.has(id))) fail('L’audit C09 désigne une injection absente du réseau.');
  if (Object.keys(audit.delivery_nodes ?? {}).some(id => nodes.get(id) !== 'exit')
    || Object.keys(audit.mixing_nodes ?? {}).some(id => nodes.get(id) !== 'interior')) {
    fail('L’audit C09 exige des nœuds de sortie pour les retraits et des nœuds intérieurs pour les mélanges.');
  }
  const fixed = plan.initial.initial.conditions.mass_injection_kg_s ?? {};
  for (const id of new Set([...Object.keys(profiles), ...Object.keys(fixed)])) {
    const rates = profiles[id]?.points.map(point => point.value) ?? [fixed[id]];
    if (rates.some(rate => rate < 0) && !Object.hasOwn(audit.delivery_nodes ?? {}, id)) {
      fail(`Le retrait de ${id} doit être suivi comme livraison ou perte dans C09.`);
    }
    if (rates.some(rate => rate > 0) && !audit.injection_nodes.includes(id)) {
      fail(`L’injection de ${id} doit être suivie et tarifée dans C09.`);
    }
  }
  if (variant && variant.charges == null) return { delivery_audit: audit };
  const charges = variant ? readCharges(readChargesFile(variant.charges)) : readCharges(cost.transport_cost);
  return { delivery_audit: audit, transport_cost: { ...cost.transport_cost, ...charges } };
}

export function planOutcome(result: Omit<TransientResponse, 'accepted_steps'>, steps: TransientStep[], request: TransientRequest, stationIds: string[]) {
  const final = steps.find(step => step.time_s === request.duration_s);
  const complete = result.status === 'converged' && result.last_accepted_time_s === request.duration_s && !!final;
  const points = steps.map(step => ({
    time: step.time_s,
    power: stationIds.reduce<number | null>((sum, station) => {
      const report = step.compressor_stations?.[station];
      if (sum == null || !report) return null;
      if (report.drives.length > 0) return sum + report.drives.reduce((value, drive) => value + drive.input_power_w, 0);
      if (['stopped', 'bypass', 'bypass_closed', 'bypass_coincident'].includes(report.mode)) return sum;
      return null;
    }, 0),
  }));
  let energy = 0;
  let coverage = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1];
    const b = points[i];
    if (a.power == null || b.power == null) continue;
    const time = b.time - a.time;
    energy += (a.power + b.power) * time / 2;
    coverage += time;
  }
  if (!stationIds.length && complete) coverage = request.duration_s;
  return { status: result.status, complete, finalStock: complete ? final.linepack_kg : null,
    driveEnergyJ: coverage ? energy : null, coveredSeconds: coverage };
}
