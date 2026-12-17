type Run = 'A' | 'B';
type Triple = [number, number, number];
type Pair<T> = Record<Run, T>;
type Prefix = { end: number; steps: number; sha256: string };
type Check = { clients: number; samples: number; checked: number; maxima: Triple | null; issue: string | null };

type Measures = {
  demand: number;
  mass: Check;
  flow: Check;
  opening: number;
  stocks: Pair<number | null>;
  fuel: Pair<Triple | null>;
  prefix: Pair<Prefix>;
};

export type Pair40Review = {
  status: 'préférence déclarée' | 'classement ouvert' | 'preuve inexploitable';
  preferred: Run | null;
  reason: string | null;
  source?: { nominal: string; first: string; second: string };
  measures?: Measures;
};

function require(condition: unknown, detail: string): asserts condition {
  if (!condition) throw new Error(`Comparaison GasLib-40 incohérente. ${detail}`);
}

function isObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function object(value: unknown, detail: string): Record<string, unknown> {
  require(isObject(value), detail);
  return value;
}

function number(value: unknown, detail: string, minimum = 0): number {
  require(typeof value === 'number' && Number.isFinite(value) && value >= minimum, detail);
  return value;
}

function reason(value: unknown, detail: string): string | null {
  require(value === null || (typeof value === 'string' && value.trim()), detail);
  return value;
}

function digest(value: unknown): string {
  require(typeof value === 'string' && /^[a-f0-9]{64}$/.test(value), 'Empreinte SHA-256 invalide.');
  return value;
}

function pair<T>(value: unknown, read: (value: unknown) => T, detail: string): Pair<T> {
  const record = object(value, detail);
  require(Object.keys(record).length === 2, detail);
  return { A: read(record.A), B: read(record.B) };
}

function check(value: Record<string, unknown>, kind: 'service' | 'debit'): Check {
  const service = kind === 'service';
  const shape = value[`grille_${kind}`];
  const label = service ? 'Grille des masses horaires invalide.' : 'Grille des débits de fin de pas invalide.';
  require(Array.isArray(shape) && shape.length === 2 && shape[0] === 29 && shape[1] === (service ? 24 : 288), label);
  const [clients, samples] = shape as [number, number];
  const checked = number(value[`points_${kind}_verifies`], 'Nombre de points contrôlés invalide.');
  require(Number.isInteger(checked) && checked <= clients * samples, 'Nombre de points contrôlés incohérent.');
  const maxima = object(value[service ? 'ecarts_max' : 'ecarts_max_debit_kg_s'], 'Écarts maximaux manquants.');
  const unit = service ? 'kg' : 'kg_s';
  const fields = [maxima[`A_${unit}`], maxima[`B_${unit}`], maxima[`A_B_${unit}`]];
  const issue = reason(value[`premier_ecart_${kind}`], 'Motif de service ou de débit manquant.');
  if (checked === 0) {
    require(fields.every(x => service ? x === 0 : x === null), 'Écarts annoncés sans point observé.');
    return { clients, samples, checked, maxima: null, issue };
  }
  const [a, b, delta] = fields.map(x => number(x, 'Écart maximal invalide.')) as Triple;
  return { clients, samples, checked, maxima: [a, b, delta], issue };
}

function fuel(value: unknown): Triple | null {
  if (value === null) return null;
  require(Array.isArray(value) && value.length === 3, 'Les trois estimations de combustible sont attendues.');
  const [left, right, trapezoid] = value.map(x => number(x, 'Estimation de combustible invalide.')) as Triple;
  require(Math.min(left, right, trapezoid) > 0 && trapezoid === 0.5 * (left + right),
    'Estimations de combustible incompatibles.');
  return [left, right, trapezoid];
}

function prefix(value: unknown): Prefix {
  const data = object(value, 'Préfixe de simulation manquant.');
  const end = number(data.end_s, 'Horizon du préfixe invalide.');
  const steps = number(data.steps, 'Nombre de pas du préfixe invalide.');
  require(end <= 43_200 && Number.isInteger(steps), 'Couverture du préfixe incohérente.');
  return { end, steps, sha256: digest(data.prefix) };
}

function full(check: Check, tolerance: number): boolean {
  return check.checked === check.clients * check.samples && check.issue === null
    && check.maxima !== null && Math.max(...check.maxima) <= tolerance;
}

function checkPreferred(preferred: Run, data: Measures, record: Record<string, unknown>) {
  require(full(data.mass, 1e-6) && full(data.flow, 1e-8), 'Couverture ou écarts incompatibles avec une préférence.');
  const { A, B } = data.prefix;
  require(A.sha256 === B.sha256 && A.end === 43_200 && A.end === B.end && A.steps >= 144 && A.steps === B.steps,
    'Préfixes incompatibles avec une préférence.');
  const maxFlow = pair(record.max_debit_kg_s, x => number(x, 'Écart de conduite invalide.'), 'Écarts des conduites manquants.');
  const refusals = pair(record.premiers_refus, x => object(x, 'Liste des refus invalide.'), 'Refus des conduites manquants.');
  require(Math.max(maxFlow.A, maxFlow.B) <= 1e-8 && !(Object.keys(refusals.A).length || Object.keys(refusals.B).length),
    'Un refus ou un écart de débit contredit la préférence.');
  const other = preferred === 'A' ? 'B' : 'A';
  const stock = data.stocks[preferred], otherStock = data.stocks[other];
  const preferredFuel = data.fuel[preferred], otherFuel = data.fuel[other];
  require(stock !== null && otherStock !== null && otherStock >= data.opening && stock >= otherStock,
    'Stocks incompatibles avec la préférence.');
  require(preferredFuel && otherFuel && Math.max(...preferredFuel) < Math.min(...otherFuel),
    'Plages de combustible incompatibles avec la préférence.');
}

/** Recognises the independent reader's summary, before the server archive upload. */
export function readPair40Review(content: string): Pair40Review | undefined {
  let value: unknown;
  try { value = JSON.parse(content); } catch { return undefined; }
  if (!isObject(value)) return undefined;
  const status = value.statut;
  if (status !== 'préférence vérifiée' && status !== 'classement ouvert' && status !== 'preuve inexploitable'
      && !('nominal_sha256' in value && ('journaux_sha256' in value || 'grille_service' in value))) return undefined;
  const why = reason(value.motif, 'Motif invalide.');
  if (status === 'preuve inexploitable') {
    require(why && Object.keys(value).length === 2, 'Forme du refus inexploitable.');
    return { status, preferred: null, reason: why };
  }
  require(status === 'préférence vérifiée' || status === 'classement ouvert', 'Statut du lecteur inconnu.');
  const preferred = value.préférence;
  if (status === 'classement ouvert') require(preferred === null && why, 'Le classement ouvert exige un motif.');
  else require((preferred === 'A' || preferred === 'B') && why === null, 'Préférence déclarée incohérente.');
  require(preferred === null || preferred === 'A' || preferred === 'B', 'Conduite inconnue.');
  require(value.rejeu_concordant === true, 'Concordance des deux passages absente.');
  const journals = object(value.journaux_sha256, 'Empreintes des deux journaux manquantes.');
  const source = { nominal: digest(value.nominal_sha256), first: digest(journals.premier), second: digest(journals.second) };
  require(source.first !== source.second, 'Les journaux doivent identifier deux passages différents.');
  const demand = number(value.demande_intégrée_kg, 'Demande intégrée invalide.');
  require(demand > 0, 'Demande intégrée nulle.');
  const common: Pair40Review = {
    status: preferred ? 'préférence déclarée' : 'classement ouvert',
    preferred, reason: why, source,
  };
  const keys = ['points_service_verifies', 'points_debit_verifies', 'ecarts_max', 'ecarts_max_debit_kg_s',
    'premier_ecart_service', 'premier_ecart_debit', 'stock_initial_kg', 'stocks_finaux_kg', 'combustible_kg',
    'prefixes', 'max_debit_kg_s', 'premiers_refus'];
  if (preferred === null && keys.every(key => !(key in value))) return common;
  const measures: Measures = {
    demand, mass: check(value, 'service'), flow: check(value, 'debit'),
    opening: number(value.stock_initial_kg, 'Stock initial invalide.'),
    stocks: pair(value.stocks_finaux_kg, x => x === null ? null : number(x, 'Stock final invalide.'), 'Stocks finaux manquants.'),
    fuel: pair(value.combustible_kg, fuel, 'Estimations de combustible manquantes.'),
    prefix: pair(value.prefixes, prefix, 'Préfixes manquants.'),
  };
  require(measures.opening > 0, 'Stock initial nul.');
  if (preferred) checkPreferred(preferred, measures, value);
  return { ...common, measures };
}
