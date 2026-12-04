import axios from 'axios';
import type { components, operations } from './apiV2.generated';

const client = axios.create({ baseURL: '/api/v2' });

type Schema = components['schemas'];

export type SteadyRequest = Schema['SteadyRequest'];
export type SteadyResponse = Schema['SteadyResponse'];
export type NetworkDocument = Schema['NetworkDocument'];
export type NetworkCatalog = Schema['NetworkCatalog'];
export type NovaRequest = Schema['NovaRequest'];
export type NovaResponse = Schema['NovaResponse'];
export type ImportReceipt = Schema['ImportReceipt'];
export type SavedExport = Schema['ExportV2'] | Schema['LegacyExport'];
export type SavedExportView = Schema['ExportV2'] | Schema['LegacyExportView'];
export type NetworkRevision =
  operations['replaceNetwork']['requestBody']['content']['application/json'];

type GasLibImport = Omit<Schema['GasLibImport'], 'net' | 'cs' | 'scn'> & {
  net: File;
  cs?: File;
  scn?: File;
};
type CartographicImport = Omit<Schema['CartographicImport'], 'nodes' | 'edges'> & {
  nodes: File;
  edges: File;
};
export type NetworkImport = GasLibImport | CartographicImport;

const exportMedia = {
  json: 'application/json',
  csv: 'text/csv',
  zip: 'application/zip',
} as const;
export type ExportFormat = keyof typeof exportMedia;

function networkPath(networkId: string): string {
  return `/networks/${encodeURIComponent(networkId)}`;
}

export const apiV2 = {
  async listNetworks(signal?: AbortSignal): Promise<NetworkCatalog> {
    const { data } = await client.get<NetworkCatalog>('/networks', { signal });
    return data;
  },
  async validateNomination(request: NovaRequest, signal?: AbortSignal): Promise<NovaResponse> {
    const { data } = await client.post<NovaResponse>('/nova/validate', request, { signal });
    return data;
  },
  async simulateSteady(request: SteadyRequest, signal?: AbortSignal): Promise<SteadyResponse> {
    const { data } = await client.post<SteadyResponse>('/simulate/steady', request, { signal });
    return data;
  },
  async readNetwork(networkId: string, signal?: AbortSignal): Promise<NetworkDocument> {
    const { data } = await client.get<NetworkDocument>(networkPath(networkId), { signal });
    return data;
  },
  async replaceNetwork(networkId: string, revision: NetworkRevision): Promise<NetworkDocument> {
    const { data } = await client.put<NetworkDocument>(networkPath(networkId), revision);
    return data;
  },
  async importNetwork(input: NetworkImport): Promise<ImportReceipt> {
    const body = new FormData();
    body.set('format', input.format);
    if (input.format === 'gaslib') {
      body.set('net', input.net);
      body.set('atmosphere_pa_abs', String(input.atmosphere_pa_abs));
      if (input.cs) body.set('cs', input.cs);
      if (input.scn) body.set('scn', input.scn);
      if (input.flow_densities) {
        body.set('flow_densities', new Blob(
          [JSON.stringify(input.flow_densities)], { type: 'application/json' },
        ));
      }
    } else {
      body.set('mapping', new Blob([JSON.stringify(input.mapping)], { type: 'application/json' }));
      body.set('nodes', input.nodes);
      body.set('edges', input.edges);
    }
    const { data } = await client.post<ImportReceipt>('/networks/import', body);
    return data;
  },
  async downloadRun(runId: string, format: ExportFormat): Promise<Blob> {
    const { data } = await client.get<Blob>(`/runs/${encodeURIComponent(runId)}/export`, {
      headers: { Accept: exportMedia[format] },
      responseType: 'blob',
    });
    return data;
  },
  async readSavedExport(archive: SavedExport): Promise<SavedExportView> {
    const { data } = await client.post<SavedExportView>('/exports/read', archive);
    return data;
  },
};
