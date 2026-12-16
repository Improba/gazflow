import { beforeEach, describe, expect, it, vi } from 'vitest';
import { apiV2, type NetworkDocument, type SteadyRequest } from './apiV2';

const calls = vi.hoisted(() => ({ get: vi.fn(), head: vi.fn(), post: vi.fn(), put: vi.fn() }));
vi.mock('axios', () => ({ default: { create: () => calls } }));

beforeEach(() => {
  vi.resetAllMocks();
});

describe('the typed v2 GazFlow client', () => {
  it('passes a stationary diagnostic to the caller without constructing values', async () => {
    const input = {
      network_id: 'GasLib-11',
      preset: 'gaz_h',
      conditions: { pressure_pa_abs: { entry02: 6_000_000 } },
    } satisfies SteadyRequest;
    const diagnostic = {
      status: 'ill_posed',
      reason: 'missing pressure anchor',
      objects: ['isolated'],
    };
    calls.post.mockResolvedValue({ data: diagnostic });
    expect(await apiV2.simulateSteady(input)).toBe(diagnostic);
    expect(calls.post).toHaveBeenCalledWith('/simulate/steady', input, { signal: undefined });
  });

  it('edits the exact network revision and URL-encodes identifiers', async () => {
    const document: NetworkDocument = {
      network_id: 'test station',
      network_sha256: 'a'.repeat(64),
      network: {
        nodes: [{ id: 's', kind: 'entry', elevation_m: 0 }],
        edges: [],
      },
    };
    calls.get.mockResolvedValue({ data: document });
    calls.put.mockResolvedValue({ data: document });
    const read = await apiV2.readNetwork(document.network_id);
    expect(calls.get).toHaveBeenCalledWith('/networks/test%20station', { signal: undefined });
    const revision = { base_sha256: read.network_sha256, network: read.network };
    expect(await apiV2.replaceNetwork(read.network_id, revision)).toBe(document);
    expect(calls.put).toHaveBeenCalledWith('/networks/test%20station', revision);
  });

  it('preserves CSV filenames, rejects duplicates, and pins the exported revision', async () => {
    const file = new File(['key,value'], 'manifest.csv');
    const nodes = new File(['id,role'], 'nodes.csv');
    calls.post.mockResolvedValue({ data: {} });
    await expect(apiV2.importNetwork({ format: 'tables', files: [file, file] })).rejects.toThrow('en double');
    await apiV2.importNetwork({ format: 'tables', files: [file, nodes] });
    const [url, form] = calls.post.mock.calls[0] as [string, FormData];
    expect(url).toBe('/networks/import');
    expect(form.get('format')).toBe('tables');
    expect(form.get('nodes.csv')).toBe(nodes);
    const input = { base_sha256: 'a'.repeat(64) };
    await apiV2.exportTables('test station', input);
    expect(calls.post).toHaveBeenLastCalledWith('/networks/test%20station/tables', input, {
      headers: { Accept: 'application/zip' }, responseType: 'blob',
    });
  });

  it('sends explicit GasLib reference conditions, and negotiates the export representation', async () => {
    calls.post.mockResolvedValue({ data: {} });
    const net = new File(['<network/>'], 'local.net');
    await apiV2.importNetwork({
      format: 'gaslib', net, atmosphere_pa_abs: 101_325,
      flow_densities: { by_id_kg_m3: { pipe1: 0.785 } },
    });
    const [url, form] = calls.post.mock.calls[0] as [string, FormData];
    expect(url).toBe('/networks/import');
    expect(form.get('net')).toBe(net);
    expect(form.get('atmosphere_pa_abs')).toBe('101325');
    expect(await (form.get('flow_densities') as Blob).text())
      .toBe('{"by_id_kg_m3":{"pipe1":0.785}}');

    const archive = new Blob(['content'], { type: 'application/zip' });
    calls.get.mockResolvedValue({ data: archive });
    expect(await apiV2.downloadRun('steady-42', 'zip')).toBe(archive);
    expect(calls.get).toHaveBeenCalledWith('/runs/steady-42/export', {
      headers: { Accept: 'application/zip' },
      responseType: 'blob',
    });
  });

  it('downloads the replayable study and posts the unmodified ZIP bytes', async () => {
    const dossier = new Blob(['Study bytes'], { type: 'application/zip' });
    calls.get.mockResolvedValue({ data: dossier });
    expect(await apiV2.downloadStudy('run/with space')).toBe(dossier);
    expect(calls.get).toHaveBeenCalledWith('/runs/run%2Fwith%20space/study', {
      headers: { Accept: 'application/zip' }, responseType: 'blob',
    });

    const response = { status: 'converged', run_id: 'new-run', accepted_steps: [] };
    const { signal } = new AbortController();
    calls.post.mockResolvedValue({ data: response });
    expect(await apiV2.replayStudy(dossier, signal)).toBe(response);
    expect(calls.post).toHaveBeenCalledWith('/studies/replay', dossier, {
      headers: { 'Content-Type': 'application/zip' }, signal,
    });
  });

  it('distinguishes a missing study from an unknown response without fetching the ZIP', async () => {
    calls.head.mockResolvedValueOnce({ status: 200, headers: { 'content-type': 'application/zip' } });
    calls.head.mockResolvedValueOnce({ status: 404, headers: {} });
    calls.head.mockResolvedValueOnce({ status: 200, headers: { 'content-type': 'text/html' } });
    expect(await apiV2.studyAvailability('run/with space')).toBe('available');
    expect(await apiV2.studyAvailability('old-run')).toBe('absent');
    expect(await apiV2.studyAvailability('unknown-run')).toBe('unknown');
    expect(calls.head).toHaveBeenNthCalledWith(1, '/runs/run%2Fwith%20space/study', {
      headers: { Accept: 'application/zip' }, signal: undefined, validateStatus: expect.any(Function),
    });
    const [, options] = calls.head.mock.calls[0];
    expect(options.validateStatus(404)).toBe(true);
    expect(options.validateStatus(500)).toBe(false);
    expect(calls.get).not.toHaveBeenCalled();
  });

  it('passes saved archive text to the compatibility reader without reserializing it', async () => {
    const original = '{"schema_version":"gazflow-export/v1","results":{"pressures":[{"node_id":"A","pressure":66.30}]}}';
    const view = { compatibility: 'modèle 0.x, non comparable', original: JSON.parse(original) };
    calls.post.mockResolvedValue({ data: view });

    expect(await apiV2.readSavedExport(original)).toBe(view);
    expect(calls.post).toHaveBeenCalledWith('/exports/read', original, {
      headers: { 'Content-Type': 'application/json' },
    });
  });

});
