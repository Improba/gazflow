import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

/**
 * Garde contre le retour d'appels vers des routes que le serveur n'expose pas
 * (l'ancienne couche `/api` v1 appelait 42 routes absentes). Le serveur ne sert que
 * `/api/health` et `/api/v2/*`, décrites par `docs/contracts/openapi-v2.yaml`.
 */

const SRC = fileURLToPath(new URL('..', import.meta.url));

function sourceFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return sourceFiles(path);
    if (!/\.(ts|vue)$/.test(name) || /\.spec\.ts$/.test(name) || name.endsWith('.generated.ts')) return [];
    return [path];
  });
}

/** Chemins du contrat v2, paramètres remplacés par `{}`. */
function contractPaths(): Set<string> {
  const generated = readFileSync(join(SRC, 'services/apiV2.generated.ts'), 'utf8');
  const paths = [...generated.matchAll(/^ {4}"(\/[^"]*)": \{/gm)].map((match) => match[1]!);
  return new Set(paths.map((path) => path.replace(/\{[^}]+\}/g, '{}')));
}

/** Chemins littéraux passés au client axios v2 (`client.get('/runs')`, gabarits compris). */
function clientCalls(source: string): string[] {
  return [...source.matchAll(/client\.(?:get|post|put|patch|delete)(?:<[^(]*>)?\(\s*(['`])(\/[^'`]*)\1/g)]
    .map((match) => match[2]!.replace(/\$\{[^}]*\}/g, '{}'));
}

describe('routes appelées par le front', () => {
  const files = sourceFiles(SRC);

  it('n’appelle sous /api que /api/health et /api/v2', () => {
    const offenders = files.flatMap((file) => {
      const source = readFileSync(file, 'utf8');
      return [...source.matchAll(/['`"](\/api(?:\/[^'`"]*)?)['`"$]/g)]
        .map((match) => match[1]!)
        .filter((path) => path !== '/api/health' && !path.startsWith('/api/v2'))
        .map((path) => `${file.slice(SRC.length)} → ${path}`);
    });
    expect(offenders).toEqual([]);
  });

  it('n’appelle que des chemins décrits par le contrat OpenAPI v2', () => {
    const known = contractPaths();
    expect(known.size).toBeGreaterThan(10);
    const apiV2 = readFileSync(join(SRC, 'services/apiV2.ts'), 'utf8');
    const calls = clientCalls(apiV2);
    expect(calls.length).toBeGreaterThan(10);
    expect(calls.filter((path) => !known.has(path))).toEqual([]);
  });
});
