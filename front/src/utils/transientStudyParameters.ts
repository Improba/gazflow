import { applyRefinement, refinementFields, type RefinementFields } from './transientRefinement';
import { defaultTransientModel } from './transientDraft';

type JsonObject = Record<string, unknown>;
type Gas = 'gaz_h' | 'methane_pur' | 'custom';
type Equation = 'gerg2008' | 'ideal_gas' | 'custom';
type Friction = 'colebrook_white' | 'hofer' | 'nikuradse';
type Integrator = 'implicit_euler' | 'tr_bdf2';

export type StudyParameters = RefinementFields & {
  gas: Gas;
  equation: Equation;
  pressureTable: boolean;
  temperature: number;
  cp: number | null;
  gasConstant: number | null;
  cellLength: number | null;
  friction: Friction;
  integrator: Integrator;
  adaptive: boolean;
  minStep: number;
  maxStep: number;
  stepRatio: number;
};
export type ParameterEdits = { [K in keyof StudyParameters]?: StudyParameters[K] | null };

// Dry Gaz H recipe, GERG TM15 table 8.1. Same molar fractions as the server preset.
const gazH = {
  CH4: 96522 / 100001, N2: 260 / 100001, CO2: 596 / 100001, C2H6: 1819 / 100001,
  C3H8: 460 / 100001, 'n-C4H10': 101 / 100001, 'i-C4H10': 98 / 100001,
  'n-C5H12': 32 / 100001, 'i-C5H12': 47 / 100001, 'n-C6H14': 66 / 100001,
};
const mixtures = { gaz_h: gazH, methane_pur: { CH4: 1 } };
const explicitFields = ['model_options', 'solver_options', 'closure'];

function parse(text: string): JsonObject {
  if (!text.trim()) return {};
  try { return object(JSON.parse(text), 'Les options'); }
  catch { throw new Error('Corriger le JSON des options pour utiliser la saisie guidée.'); }
}

function object(value: unknown, name: string): JsonObject {
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) return value as JsonObject;
  throw new Error(`${name} doit être un objet dans le JSON du modèle.`);
}

function resolve(text: string, hasComposition: boolean) {
  const root = parse(text);
  const explicit = explicitFields.some(key => Object.hasOwn(root, key));
  const hasPreset = Object.hasOwn(root, 'preset');
  if (explicit && hasPreset) throw new Error('Choisir un préréglage ou un modèle explicite dans le JSON.');
  if (explicit) return root;
  const base = hasPreset ? { preset: root.preset } : defaultTransientModel(hasComposition);
  if (!('preset' in base)) return { ...root, ...structuredClone(base) };
  const id = base.preset;
  const methane = id === 'methane_pur' || id === 'g20_nominal' || id === 'pure_ch4';
  const gas = id === 'gaz_h' ? 'gaz_h' : methane ? 'methane_pur' : undefined;
  if (!gas) throw new Error('Pour ce préréglage, utiliser l’éditeur JSON.');
  delete root.preset;
  return { ...root, model_options: {}, solver_options: {}, closure: {
    mole_fractions: { ...mixtures[gas] }, temperature_k: 288.15, eos: { model: 'gerg2008' },
  } };
}

function scopes(root: JsonObject) {
  const model = object(root.model_options, 'Le modèle');
  const solver = object(root.solver_options, 'Le solveur');
  const closure = object(root.closure, 'Le gaz');
  const eos = object(closure.eos, 'L’équation d’état');
  const steps = solver.step_control === undefined ? {} : object(solver.step_control, 'Le contrôle du pas');
  return { model, solver, closure, eos, steps };
}

function number(value: unknown, label: string, minimum = 0, inclusive = false): number {
  if (typeof value !== 'number' || !Number.isFinite(value) || (inclusive ? value < minimum : value <= minimum)) {
    throw new Error(`${label} attend une valeur ${inclusive ? `d’au moins ${minimum}` : 'positive'}.`);
  }
  return value;
}

function optionalNumber(value: unknown, label: string): number | null {
  return value == null ? null : number(value, label);
}

function choice<T extends string>(value: unknown, allowed: readonly T[], name: string): T {
  const selected = allowed.find(item => item === value);
  if (!selected) throw new Error(`${name} inconnue dans le JSON du modèle.`);
  return selected;
}

function gasLabel(fractions: JsonObject): Gas {
  const keys = Object.keys(fractions).filter(key => fractions[key] !== 0);
  for (const id of ['gaz_h', 'methane_pur'] as const) {
    const mixture: JsonObject = mixtures[id];
    if (keys.length === Object.keys(mixture).length && keys.every(key => fractions[key] === mixture[key])) return id;
  }
  return 'custom';
}

export function readStudyParameters(text: string, hasComposition = false): StudyParameters {
  const root = resolve(text, hasComposition);
  const { model, solver, closure, eos, steps } = scopes(root);
  if (root.gerg_isothermal_table !== undefined && typeof root.gerg_isothermal_table !== 'boolean') {
    throw new Error('Choix de la table GERG invalide dans le JSON.');
  }
  const equation: Equation = eos.model === 'ideal_gas' || eos.model === 'gerg2008' ? eos.model : 'custom';
  if (equation !== 'custom' && (model.eos ?? 'gerg2008') !== equation) {
    throw new Error('Les deux déclarations de l’équation d’état diffèrent dans le JSON.');
  }
  if (steps.adaptive !== undefined && typeof steps.adaptive !== 'boolean') throw new Error('Régime du pas invalide dans le JSON.');
  return {
    ...refinementFields(root),
    gas: gasLabel(object(closure.mole_fractions, 'La composition')),
    equation, pressureTable: root.gerg_isothermal_table === true, temperature: number(closure.temperature_k, 'La température'),
    cp: optionalNumber(eos.cp_j_kg_k, 'La capacité thermique cp'),
    gasConstant: optionalNumber(eos.specific_gas_constant_j_kg_k, 'La constante spécifique R'),
    cellLength: optionalNumber(closure.max_cell_length_m, 'La longueur maximale de maille'),
    friction: choice(model.friction ?? 'colebrook_white', ['colebrook_white', 'hofer', 'nikuradse'] as const, 'Loi de frottement'),
    integrator: choice(solver.integrator ?? 'implicit_euler', ['implicit_euler', 'tr_bdf2'] as const, 'Méthode d’intégration'),
    adaptive: steps.adaptive !== false, minStep: number(steps.min_seconds ?? 0.1, 'Le pas minimal'),
    maxStep: number(steps.max_seconds ?? 300, 'Le pas maximal'), stepRatio: number(steps.max_step_ratio ?? 2, 'Le rapport maximal des pas', 1, true),
  };
}

export function lengthForCellCount(length: number, count: number): number {
  if (!Number.isSafeInteger(count) || count < 1) throw new Error('Saisir un nombre entier de mailles supérieur à zéro.');
  const exact = number(length / count, 'La longueur de maille');
  // The backend takes ceil(pipe length / maximum). Correct a rounded-down quotient only when needed.
  const maximum = Math.ceil(length / exact) > count ? exact * (1 + Number.EPSILON) : exact;
  if (Math.ceil(length / maximum) !== count) throw new Error('Ce nombre de mailles ne peut pas être représenté pour cette conduite.');
  return maximum;
}

export function applyStudyParameters(text: string, edits: ParameterEdits, hasComposition = false, duration = Infinity): string {
  if (!Object.keys(edits).length) return text;
  const current = readStudyParameters(text, hasComposition);
  const next = { ...current, ...edits };
  const root = resolve(text, hasComposition);
  const { model, solver, closure, eos, steps } = scopes(root);
  if (next.pressureTable && (next.equation !== 'gerg2008' || hasComposition || model.quality || model.thermal
    || closure.quality || closure.thermal)) {
    throw new Error('Désactiver la table GERG ou choisir GERG-2008 à température et composition fixes.');
  }
  if (edits.pressureTable === true) root.gerg_isothermal_table = true;
  if (edits.pressureTable === false) delete root.gerg_isothermal_table;
  const gasChanged = edits.gas !== undefined && edits.gas !== current.gas;
  if (current.equation === 'custom' && (gasChanged || edits.equation !== undefined)) {
    throw new Error('Modifier le gaz et l’équation spécialisée dans le JSON.');
  }
  if (gasChanged && edits.gas && edits.gas !== 'custom') closure.mole_fractions = { ...mixtures[edits.gas] };
  if (edits.temperature !== undefined) closure.temperature_k = number(edits.temperature, 'La température');
  if (edits.cellLength === null) delete closure.max_cell_length_m;
  else if (edits.cellLength !== undefined) closure.max_cell_length_m = number(edits.cellLength, 'La longueur maximale de maille');
  if (edits.friction != null) model.friction = edits.friction;
  if (edits.integrator != null) solver.integrator = edits.integrator;
  if (edits.equation != null && edits.equation !== 'custom' && current.equation !== 'custom') {
    model.eos = edits.equation;
    eos.model = edits.equation;
  }
  if (next.equation === 'ideal_gas' && (edits.equation !== undefined || edits.cp !== undefined || edits.gasConstant !== undefined)) {
    eos.cp_j_kg_k = number(next.cp, 'La capacité thermique cp');
    if (next.gasConstant === null) delete eos.specific_gas_constant_j_kg_k;
    else eos.specific_gas_constant_j_kg_k = number(next.gasConstant, 'La constante spécifique R');
  } else if (edits.equation === 'gerg2008' && current.equation === 'ideal_gas') {
    delete eos.cp_j_kg_k;
    delete eos.specific_gas_constant_j_kg_k;
  }
  if (edits.adaptive !== undefined || edits.minStep !== undefined || edits.maxStep !== undefined || edits.stepRatio !== undefined) {
    const min = number(next.minStep, 'Le pas minimal');
    const max = number(next.maxStep, 'Le pas maximal');
    if (min > max) throw new Error('Le pas minimal doit être inférieur ou égal au pas maximal.');
    if (edits.adaptive != null) steps.adaptive = edits.adaptive;
    if (edits.minStep !== undefined) steps.min_seconds = min;
    if (edits.maxStep !== undefined) steps.max_seconds = max;
    if (edits.stepRatio !== undefined) steps.max_step_ratio = number(edits.stepRatio, 'Le rapport maximal des pas', 1, true);
    solver.step_control = steps;
  }
  applyRefinement(root, { ...next, windows: next.windows ?? [] }, edits, duration);
  // A local time cap alone must not replace a preset with a hand-built gas model.
  if (!hasComposition && Object.keys(edits).every(key => ['jumpSpan', 'jumpStep', 'windows'].includes(key))) {
    const original = parse(text);
    if (!explicitFields.some(key => Object.hasOwn(original, key))) {
      const selected = { ...original, preset: original.preset ?? 'gaz_h', post_jump: root.post_jump, step_windows: root.step_windows };
      return JSON.stringify(selected, null, 2);
    }
  }
  return JSON.stringify(root, null, 2);
}
