import type { TransientRequest } from '../services/apiV2';

type Model = Partial<TransientRequest>;
type Window = NonNullable<Model['step_windows']>[number];
export type WindowDraft = { [K in keyof Window]: number | null };
export type RefinementFields = {
  jumpSpan: number | null;
  jumpStep: number | null;
  windows: WindowDraft[];
  maxParcels: number | null;
  binWidth: number | null;
  outletCount: number | null;
  horizon: number | null;
  subdivisions: number | null;
};

export function refinementFields(root: Model): RefinementFields {
  const jump = root.post_jump;
  const selection = root.parcel_refinement;
  const reduction = root.parcel_reduction;
  if (root.step_windows !== undefined && (!Array.isArray(root.step_windows) ||
      root.step_windows.length > 1024 || root.step_windows.some(w => !w || typeof w !== 'object'))) {
    throw new Error('Saisir une liste de 1 024 fenêtres au maximum.');
  }
  return {
    jumpSpan: jump?.span_s ?? null, jumpStep: jump?.max_seconds ?? null,
    windows: root.step_windows ?? [],
    maxParcels: reduction?.max_parcels_per_pipe ?? null, binWidth: reduction?.mole_fraction_bin_width ?? null,
    outletCount: selection?.outlet_count ?? null, horizon: selection?.horizon_s ?? null,
    subdivisions: selection?.subdivisions ?? null,
  };
}

export function checkRefinement(root: Model, duration: number) {
  const control = root.solver_options?.step_control;
  const min = control?.min_seconds ?? 0.1;
  const max = control?.max_seconds ?? 300;
  const validCap = (cap: number) => Number.isFinite(cap) && cap >= min && cap <= max;
  const jump = root.post_jump;
  if (jump !== undefined && (!jump || !Number.isFinite(jump.span_s) || jump.span_s <= 0 || !validCap(jump.max_seconds))) {
    throw new Error('Après un saut, saisir une durée positive et un pas compris entre les bornes du solveur.');
  }
  let end = 0;
  for (const w of refinementFields(root).windows) {
    if (w.start_s === null || !Number.isFinite(w.start_s) || w.start_s < end ||
        w.end_s === null || !Number.isFinite(w.end_s) || w.end_s <= w.start_s || w.end_s > duration ||
        w.max_seconds === null || !validCap(w.max_seconds)) {
      throw new Error('Ordonner les fenêtres sans chevauchement dans la durée étudiée et respecter les bornes du pas.');
    }
    end = w.end_s;
  }
  const selection = root.parcel_refinement;
  const reduction = root.parcel_reduction;
  if (reduction !== undefined && (!reduction || !Number.isSafeInteger(reduction.max_parcels_per_pipe)
      || reduction.max_parcels_per_pipe < 1 || !Number.isFinite(reduction.mole_fraction_bin_width)
      || reduction.mole_fraction_bin_width < Number.EPSILON || reduction.mole_fraction_bin_width > 1
      || !(root.closure?.quality || root.closure?.thermal))) {
    throw new Error('La réduction exige un suivi matière ou thermique, une capacité entière positive et une largeur entre ε et 1.');
  }
  if (selection === undefined) return;
  const integer = (n: number, lower: number) => Number.isInteger(n) && n >= lower && n <= 0xffffffff;
  if (!selection || !root.closure?.quality || !root.model_options?.quality || !reduction
      || !integer(selection.outlet_count, 1) || !integer(selection.subdivisions, 2)
      || !Number.isFinite(selection.horizon_s) || selection.horizon_s <= 0 || selection.horizon_s > duration
      || reduction.mole_fraction_bin_width / selection.subdivisions < Number.EPSILON) {
    throw new Error('Le raffinement exige le suivi de composition, la réduction, au moins une sortie et deux subdivisions, et un horizon dans la durée étudiée.');
  }
}

export function applyRefinement(root: Record<string, unknown>, fields: RefinementFields,
  edits: Partial<Record<keyof RefinementFields, unknown>>, duration: number) {
  const { jumpSpan, jumpStep, windows, maxParcels, binWidth, outletCount, horizon, subdivisions } = fields;
  if ('jumpSpan' in edits || 'jumpStep' in edits) {
    if (jumpSpan === null && jumpStep === null) delete root.post_jump;
    else root.post_jump = { span_s: jumpSpan, max_seconds: jumpStep };
  }
  if ('windows' in edits) {
    if (!windows.length) delete root.step_windows;
    else root.step_windows = windows;
  }
  if ('maxParcels' in edits || 'binWidth' in edits) {
    if (maxParcels === null && binWidth === null) delete root.parcel_reduction;
    else root.parcel_reduction = { ...(root.parcel_reduction as object),
      max_parcels_per_pipe: maxParcels, mole_fraction_bin_width: binWidth };
  }
  if ('outletCount' in edits || 'horizon' in edits || 'subdivisions' in edits) {
    if (outletCount === null && horizon === null && subdivisions === null) delete root.parcel_refinement;
    else root.parcel_refinement = { outlet_count: outletCount, horizon_s: horizon, subdivisions };
  }
  checkRefinement(root, duration);
}
