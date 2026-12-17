import type { InletPressureReview } from 'src/services/apiV2';

type Decision = InletPressureReview['decisions'][number];
export type PressureReviewRow = {
  object: string;
  from: string;
  to: string;
  original: string;
  kind?: Decision['interpretation']['kind'];
  minimum?: number | string | null;
  source: string;
};
export type PressureReviewPreview = { fingerprint: string; rows: PressureReviewRow[] };
const FIELD = 'pressureInMin';
const VERSION = 'gazflow-gaslib-inlet-pressure-review/v1';

export async function inspectGasLibNet(file: File): Promise<PressureReviewPreview> {
  const contents = await file.arrayBuffer();
  const xml = new DOMParser().parseFromString(new TextDecoder().decode(contents), 'application/xml');
  if (xml.doctype || xml.documentElement.localName !== 'network' || xml.getElementsByTagNameNS('*', 'parsererror').length) {
    throw new Error('Topologie XML GasLib invalide.');
  }
  const connections = [...xml.documentElement.children].find(tag => tag.localName === 'connections');
  const rows: PressureReviewRow[] = [];
  for (const tag of connections?.children ?? []) {
    if (tag.localName !== 'controlValve' && tag.localName !== 'compressorStation') continue;
    const min = [...tag.children].find(child => child.localName === FIELD && child.getAttribute('unit') === 'bar');
    const original = min?.getAttribute('value');
    if (!original || !/^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$/.test(original) || Number(original) !== 0) continue;
    const object = tag.getAttribute('id');
    if (!object || rows.some(row => row.object === object)) throw new Error('Identifiant d’ouvrage absent ou dupliqué.');
    rows.push({ object, from: tag.getAttribute('from') ?? '', to: tag.getAttribute('to') ?? '', original, source: '' });
  }
  if (!rows.length) return { fingerprint: '', rows };
  const digest = await crypto.subtle.digest('SHA-256', contents);
  const fingerprint = [...new Uint8Array(digest)].map(byte => byte.toString(16).padStart(2, '0')).join('');
  return { fingerprint, rows };
}

export function makePressureReview(preview: PressureReviewPreview | undefined, atmosphere: number): InletPressureReview | undefined {
  if (!preview?.rows.length || !Number.isFinite(atmosphere) || atmosphere <= 0) return undefined;
  const decisions: Decision[] = [];
  for (const row of preview.rows) {
    const source = row.source.trim();
    if (!source || [...source].length > 512 || /\p{Cc}/u.test(source)) return undefined;
    if (row.kind === 'zero_gauge') {
      decisions.push({ object: row.object, source, interpretation: { kind: 'zero_gauge' } });
    } else if (row.kind === 'corrected_absolute' && typeof row.minimum === 'number'
      && Number.isFinite(row.minimum) && row.minimum >= atmosphere) {
      decisions.push({ object: row.object, source, interpretation: { kind: 'corrected_absolute', minimum_pa_abs: row.minimum } });
    } else return undefined;
  }
  return { schema_version: VERSION, net_sha256: preview.fingerprint, atmosphere_pa_abs: atmosphere, decisions };
}

export function restorePressureReview(preview: PressureReviewPreview, input: unknown): { preview: PressureReviewPreview; atmosphere: number } {
  const file = input as Partial<InletPressureReview> | null;
  if (file?.schema_version !== VERSION || !Array.isArray(file.decisions) || !preview.rows.length) {
    throw new Error('Fichier de revue des minima d’entrée non reconnu.');
  }
  if (file.net_sha256 !== preview.fingerprint) throw new Error('La revue vise une autre empreinte de topologie.');
  if (file.decisions.some(item => !item || typeof item.object !== 'string' || typeof item.source !== 'string'
    || !item.interpretation || !['zero_gauge', 'corrected_absolute'].includes(item.interpretation.kind))) {
    throw new Error('Décision de revue incomplète.');
  }
  const decisions = new Map(file.decisions.map(item => [item.object, item]));
  if (decisions.size !== preview.rows.length || file.decisions.length !== preview.rows.length
    || preview.rows.some(row => !decisions.has(row.object))) throw new Error('La revue doit couvrir les minima affichés une seule fois chacun.');
  const next = {
    ...preview,
    rows: preview.rows.map(row => {
      const decision = decisions.get(row.object)!;
      const interpretation = decision.interpretation;
      return { ...row, source: decision.source, kind: interpretation.kind,
        minimum: interpretation.kind === 'corrected_absolute' ? interpretation.minimum_pa_abs : undefined };
    }),
  };
  const atmosphere = file.atmosphere_pa_abs;
  if (typeof atmosphere !== 'number' || !makePressureReview(next, atmosphere)) throw new Error('La revue contient une pression ou une source invalide.');
  return { preview: next, atmosphere };
}
