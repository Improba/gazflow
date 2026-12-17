import { twoGasDays, utcText, type PlanDay } from './transportPlan';

const schema = 'gazflow-plan49-review/v1';
const zone = 'Europe/Paris';
const day: PlanDay = { date: '2025-10-25', cutoff: '06:00', zone };
const step = 300;
const network = '21bbca5c4da58dc920ce2e00a051ce7deef2d1fd1bafa348f884652a6674ad66';
const b14 = 'f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512';
const nomination = 'e21134e1bc9481d17f58a1af1b0b4a4f2551ffba0d6297411f5e6ac6a0bee56c';

function check(condition: unknown, detail: string): asserts condition {
  if (!condition) throw new Error(detail);
}

function record(value: unknown, keys: string[], detail: string): Record<string, unknown> {
  check(value !== null && typeof value === 'object' && !Array.isArray(value)
    && Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key)), detail);
  return value as Record<string, unknown>;
}

function readNumber(value: unknown, name: string) {
  check(typeof value === 'number' && Number.isFinite(value), `${name} invalide.`);
  return value;
}

function readDigest(value: unknown) {
  check(typeof value === 'string' && /^[a-f0-9]{64}$/.test(value), 'Empreinte de provenance invalide.');
  return value;
}

function sequence(value: unknown, expected: number[]) {
  return Array.isArray(value) && value.length === expected.length && expected.every((item, index) => value[index] === item);
}

function readCalendar(value: unknown) {
  const calendar = record(value, ['zone', 'local_cutoff', 'start_utc', 'j1_utc', 'end_utc', 'hours', 'decision_s', 'duration_s'],
    'Calendrier à 49 h incomplet.');
  const period = twoGasDays(day);
  const start = utcText(period.start), j1 = utcText(period.boundary), end = utcText(period.end);
  check(calendar.zone === zone && calendar.local_cutoff === day.cutoff && calendar.start_utc === start
    && calendar.j1_utc === j1 && calendar.end_utc === end && sequence(calendar.hours, [25, 24])
    && calendar.decision_s === period.day1 && calendar.duration_s === period.duration && period.duration === 49 * 3600,
  'Calendrier incompatible avec le changement d’heure et la coupure de ce banc.');
  return { start, j1, end, zone, cut: period.day1, duration: period.duration };
}

function readRun(value: unknown, opening: number, expectedSteps: number) {
  const run = record(value, ['schedule_sha256', 'trace_sha256', 'accepted_steps', 'final_kg', 'boundary_kg', 'residual_kg', 'fuel_kg'],
    'Résultat d’une conduite incomplet.');
  const closing = readNumber(run.final_kg, 'Stock final');
  const boundary = readNumber(run.boundary_kg, 'Apport net');
  const residual = readNumber(run.residual_kg, 'Résidu massique');
  check(run.accepted_steps === expectedSteps && closing >= opening && Math.abs(residual) <= 1e-7
    && Math.abs(closing - opening - boundary) <= 1e-7 + 1e-10 * opening,
  'Stock, bilan massique ou nombre de pas incohérents.');
  const fuel = run.fuel_kg;
  check(Array.isArray(fuel) && fuel.length === 3, 'Les trois estimations de combustible sont attendues.');
  const left = readNumber(fuel[0], 'Combustible, rectangles de gauche');
  const right = readNumber(fuel[1], 'Combustible, rectangles de droite');
  const trapezoid = readNumber(fuel[2], 'Combustible, trapèzes');
  check(Math.min(left, right, trapezoid) > 0 && Math.abs(trapezoid - (left + right) / 2) <= 1e-6,
    'Estimations de combustible incohérentes.');
  return { closing, left, right, trapezoid, schedule: readDigest(run.schedule_sha256), trace: readDigest(run.trace_sha256) };
}

export function parsePlan49Review(text: string) {
  let parsed: unknown;
  try { parsed = JSON.parse(text); } catch { throw new Error('Rapport JSON illisible.'); }
  const data = record(parsed, ['schema_version', 'status', 'scope', 'b14_sha256', 'network_sha256', 'nomination_sha256',
    'initial_sha256', 'journals_sha256', 'calendar', 'prefix', 'command', 'service', 'opening_kg', 'stock_delta_kg', 'runs', 'cost'],
  'Rapport de comparaison incomplet ou de format différent.');
  check(data.schema_version === schema && data.status === 'checked' && data.scope === 'gazlib40_r11_service_massique'
    && data.network_sha256 === network && data.b14_sha256 === b14 && data.nomination_sha256 === nomination,
  'Rapport incompatible avec le dossier GasLib-40 de 49 h.');
  const calendar = readCalendar(data.calendar);
  const prefix = record(data.prefix, ['prefix', 'end_s', 'steps'], 'Passé gelé absent.');
  check(prefix.end_s === calendar.cut && prefix.steps === calendar.cut / step, 'Préfixe incomplet à la coupure.');
  const journals = record(data.journals_sha256, ['inputs', 'first', 'second'], 'Empreintes des journaux absentes.');
  const provenance = { network, b14, nomination, initial: readDigest(data.initial_sha256), prefix: readDigest(prefix.prefix),
    inputs: readDigest(journals.inputs), first: readDigest(journals.first), second: readDigest(journals.second) };
  const command = record(data.command, ['station', 'configuration', 'machine', 'rpm', 'ramp_end_s'], 'Commande de station absente.');
  const speeds = record(command.rpm, ['A', 'B'], 'Vitesses des deux conduites absentes.');
  check(command.station === 'compressorStation_4' && command.configuration === 'config_1' && command.machine === 'compressor_4'
    && command.ramp_end_s === calendar.cut + 3600 && sequence(speeds.A, [7000, 7000]) && sequence(speeds.B, [7000, 6500]),
  'Commande de la station 4 incompatible avec ce banc.');
  const cost = record(data.cost, ['status', 'purchase_eur_per_kg', 'amount_eur', 'reason'], 'Motif de coût absent.');
  check(cost.status === 'unavailable' && cost.purchase_eur_per_kg === null && cost.amount_eur === null
    && cost.reason === 'price_and_supply_provenance_unavailable_at_pressure_anchor', 'Déclaration de coût incompatible.');
  const coverage = record(data.service, ['clients', 'client_hours', 'client_instants', 'requested_kg', 'max_mass_error_kg', 'max_flow_error_kg_s'],
    'Contrôle du service incomplet.');
  const steps = calendar.duration / step;
  const clients = 29, clientHours = clients * 49, clientInstants = clients * steps;
  const requested = readNumber(coverage.requested_kg, 'Demande cumulée');
  const massError = readNumber(coverage.max_mass_error_kg, 'Écart de masse horaire');
  const flowError = readNumber(coverage.max_flow_error_kg_s, 'Écart de débit');
  check(coverage.clients === clients && coverage.client_hours === clientHours && coverage.client_instants === clientInstants
    && requested > 0 && massError >= 0 && massError <= 1e-6 && flowError >= 0 && flowError <= 1e-8,
  'Couverture ou écarts du service incompatibles.');
  const opening = readNumber(data.opening_kg, 'Stock initial');
  check(opening > 0, 'Stock initial nul ou négatif.');
  const runs = record(data.runs, ['A', 'B'], 'Les deux conduites sont requises.');
  const a = readRun(runs.A, opening, steps), b = readRun(runs.B, opening, steps);
  const stockDelta = b.closing - a.closing;
  check(a.schedule !== b.schedule && a.trace !== b.trace && data.stock_delta_kg === stockDelta,
    'Identité des plans ou différence de stock incohérente.');
  return { calendar, provenance, opening, stockDelta, a, b, service: { clients, clientHours, clientInstants, requested, massError, flowError } };
}

export type Plan49Review = ReturnType<typeof parsePlan49Review>;

export async function readPlan49Review(file: Blob, expectedSha256: string): Promise<Plan49Review> {
  const expected = expectedSha256.trim().toLowerCase();
  check(/^[a-f0-9]{64}$/.test(expected), 'Saisir les 64 caractères de l’empreinte SHA-256 transmise.');
  check(file.size > 0 && file.size <= 64 * 1024, 'Choisir un rapport non vide de 64 Kio au plus.');
  check(globalThis.crypto?.subtle, 'La vérification du fichier nécessite HTTPS ou localhost.');
  const bytes = await file.arrayBuffer();
  const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));
  const actual = Array.from(hash, byte => byte.toString(16).padStart(2, '0')).join('');
  check(actual === expected, 'Le fichier diffère de l’empreinte SHA-256 transmise.');
  return parsePlan49Review(new TextDecoder('utf-8', { fatal: true }).decode(bytes));
}
