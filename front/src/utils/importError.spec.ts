import axios from 'axios';
import { describe, expect, it } from 'vitest';

import { formatImportError, httpStatusMessage } from './importError';

/** Erreur axios avec réponse HTTP, comme celle levée par le client sur un statut ≥ 400. */
function httpError(status: number, data: unknown) {
  return new axios.AxiosError(
    `Request failed with status code ${status}`,
    status >= 500 ? 'ERR_BAD_RESPONSE' : 'ERR_BAD_REQUEST',
    undefined,
    undefined,
    {
      status,
      statusText: '',
      headers: {},
      config: { headers: new axios.AxiosHeaders() },
      data,
    },
  );
}

describe('formatImportError', () => {
  it('returns API error payload from axios responses', () => {
    expect(formatImportError(httpError(422, { error: 'nœud orphelin: ORPH01' })))
      .toBe('nœud orphelin: ORPH01');
  });

  it('joins the fields of a v2 Problem body', () => {
    expect(formatImportError(httpError(400, {
      field: 'closure.max_cell_length_m', object: 'P1', reason: 'doit être positif',
    }))).toBe('closure.max_cell_length_m · P1 · doit être positif');
  });

  it('keeps the role message for 403', () => {
    expect(formatImportError(httpError(403, { field: 'role', reason: 'refusé' })))
      .toBe('Votre rôle ne permet pas cette opération.');
  });

  it('explains a 413 without structured body in French', () => {
    const message = formatImportError(httpError(413, ''));
    expect(message).toBe(httpStatusMessage(413));
    expect(message).toContain('trop volumineuse');
    expect(message).not.toContain('Request failed');
  });

  it('adds a short plain-text server body as detail', () => {
    expect(formatImportError(httpError(413, 'length limit exceeded')))
      .toBe(`${httpStatusMessage(413)} Détail : length limit exceeded`);
  });

  it('ignores an HTML gateway page and explains the 502', () => {
    const message = formatImportError(httpError(502, '<html><body>Bad Gateway</body></html>'));
    expect(message).toBe(httpStatusMessage(502));
    expect(message).toContain('passerelle');
  });

  it('gives a French label for 429, 503, 504 and other statuses', () => {
    for (const status of [429, 503, 504, 507, 418]) {
      const message = formatImportError(httpError(status, undefined));
      expect(message).not.toContain('Request failed');
      expect(message).toContain(`(${status})`);
    }
  });

  it('explains a network failure without response', () => {
    const err = new axios.AxiosError('Network Error', 'ERR_NETWORK');
    expect(formatImportError(err)).toContain('Serveur injoignable');
  });

  it('explains a client timeout', () => {
    const err = new axios.AxiosError('timeout of 1000ms exceeded', 'ECONNABORTED');
    expect(formatImportError(err)).toBe('Délai dépassé : le serveur n’a pas répondu à temps.');
  });

  it('falls back to Error.message', () => {
    expect(formatImportError(new Error('fichier manquant'))).toBe('fichier manquant');
  });
});
