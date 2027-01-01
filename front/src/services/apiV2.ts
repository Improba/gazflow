import axios from 'axios';
import { authorize, signOut } from './access';
import type { components, operations } from './apiV2.generated';

const client = axios.create({ baseURL: '/api/v2' });

client.interceptors.request.use(config => {
  const bearer = authorize(config.url ?? '');
  if (bearer) config.headers.set('Authorization', bearer);
  return config;
});
client.interceptors.response.use(undefined, failure => {
  if (axios.isAxiosError(failure) && failure.response?.status === 401) signOut();
  return Promise.reject(failure);
});

type Schema = components['schemas'];

export type RunReview = Schema['RunReview'];
export type NodeQuality = Schema['NodeQuality'];
export type SteadyValues = Schema['SteadyValues'];
export type SteadyRequest = Schema['SteadyRequest'];
export type SteadyResponse = Schema['SteadyResponse'];
export type NetworkDocument = Schema['NetworkDocument'];
export type NetworkCatalog = Schema['NetworkCatalog'];
export type InletPressureReview = Schema['InletPressureReview'];
export type NetworkRevisionHistory = Schema['NetworkRevisionHistory'];
export type NetworkRevisionView = Schema['NetworkRevisionView'];
export type NovaRequest = Schema['NovaRequest'];
export type NovaResponse = Schema['NovaResponse'];
export type TransientRequest = Schema['TransientRequest'];
export type BalanceSummary = Schema['BalanceSummary'];
export type TransientStep = Schema['TransientStep'];
export type StudyJob = Schema['StudyJob'];
export type StudyBlockPage = Schema['StudyBlockPage'];
export type JobSubmission = Schema['JobSubmission'];
export type TransientResponse = Schema['TransientResponse'];
export type RunSummary = Schema['RunSummary'];
export type StreamTicket = Schema['StreamTicket'];
export type StreamMessage = Schema['StreamMessage'];
export type StreamTerminal = Extract<StreamMessage, { last_accepted_time_s: number | null }>;
export type CalibrationRequest = Schema['CalibrationRequest'];
export type CalibrationResponse = Schema['CalibrationResponse'];
export type CapacityRequest = Schema['CapacityRequest'];
export type CapacityResponse = Schema['CapacityResponse'];
export type ComparisonRequest = Schema['ComparisonRequest'];
export type ComparisonResponse = Schema['ComparisonResponse'];
export type ContingencyRequest = Schema['ContingencyRequest'];
export type ContingencyResponse = Schema['ContingencyResponse'];
export type TubeStudy = Schema['TubeStudy'];
export type TubeReport = Schema['TubeReport'];
export type VesselStudy = Schema['VesselStudy'];
export type VesselRun = Schema['VesselRun'];
export type VesselSeries = Schema['VesselSeries'];
export type ReservoirStudy = Schema['ReservoirStudy'];
export type ReservoirRun = Schema['ReservoirRun'];
export type CharacteristicPipeStudy = Schema['CharacteristicPipeStudy'];
export type CharacteristicPipeRun = Schema['CharacteristicPipeRun'];
export type CharacteristicPipeStep = Schema['CharacteristicPipeStep'];
export type ImportReceipt = Schema['ImportReceipt'];
export type SavedExport = Schema['ExportV2'] | Schema['LegacyExport'] | Schema['LocalTransientResult'];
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
type TablesImport = { format: Schema['TablesImport']['format']; files: File[] };
export type NetworkImport = GasLibImport | CartographicImport | TablesImport;

const exportMedia = {
  json: 'application/json',
  csv: 'text/csv',
  zip: 'application/zip',
} as const;
export type ExportFormat = keyof typeof exportMedia;
export type StudyAvailability = 'available' | 'absent' | 'unknown';
export type StudyMatchRequest = Schema['StudyMatchRequest'];
export type StudyMatchReport = Schema['StudyMatchReport'];

function networkPath(networkId: string): string {
  return `/networks/${encodeURIComponent(networkId)}`;
}

export const apiV2 = {
  async readApproval(runId: string): Promise<RunReview> {
    return (await client.get<RunReview>(`/runs/${encodeURIComponent(runId)}/approval`)).data;
  },
  async readReviewedRun(runId: string): Promise<Schema['ReviewedRun']> {
    const { data } = await client.get<Schema['ReviewedRun']>(`/runs/${encodeURIComponent(runId)}/review`);
    if (data?.archive?.result?.run_id !== runId || data?.review?.run_id !== runId ||
        !/^[0-9a-f]{64}$/.test(data.review.revision_sha256)) {
      throw new Error('La version reçue ne correspond pas au résultat demandé.');
    }
    return data;
  },
  async approveRun(review: RunReview): Promise<RunReview> {
    return (await client.post<RunReview>(`/runs/${encodeURIComponent(review.run_id)}/approval`, {
      revision_sha256: review.revision_sha256,
    })).data;
  },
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
  async simulateTransient(request: Omit<TransientRequest, 'delivery'>, signal?: AbortSignal): Promise<TransientResponse> {
    const { data } = await client.post<TransientResponse>('/simulate/transient', { ...request, delivery: 'batch' }, { signal });
    return data;
  },
  async simulateTube(request: TubeStudy, signal?: AbortSignal): Promise<TubeReport> {
    const { data } = await client.post<TubeReport>('/studies/tube', request, { signal });
    return data;
  },
  async simulateVessel(request: VesselStudy, signal?: AbortSignal): Promise<VesselRun> {
    const { data } = await client.post<VesselRun>('/studies/vessel', request, { signal });
    return data;
  },
  async simulateReservoir(request: ReservoirStudy, signal?: AbortSignal): Promise<ReservoirRun> {
    const { data } = await client.post<ReservoirRun>('/studies/reservoir', request, { signal });
    return data;
  },
  async simulateCharacteristicPipe(request: CharacteristicPipeStudy, signal?: AbortSignal): Promise<CharacteristicPipeRun> {
    const { data } = await client.post<CharacteristicPipeRun>('/studies/characteristic-pipe', request, { signal });
    return data;
  },
  async enqueueStudy(input: JobSubmission, signal?: AbortSignal): Promise<StudyJob> {
    const { data } = await client.post<StudyJob>('/jobs', input, { signal });
    return data;
  },
  async readStudyJob(id: string, signal?: AbortSignal): Promise<StudyJob> {
    const { data } = await client.get<StudyJob>(`/jobs/${encodeURIComponent(id)}`, { signal });
    return data;
  },
  async readStudyBlocks(id: string, after: number, signal?: AbortSignal): Promise<StudyBlockPage> {
    const { data } = await client.get<StudyBlockPage>(`/jobs/${encodeURIComponent(id)}/blocks`, {
      params: { after, limit: 16 }, signal,
    });
    return data;
  },
  async startTransient(request: Omit<TransientRequest, 'delivery'>, signal?: AbortSignal): Promise<StreamTicket> {
    const { data } = await client.post<StreamTicket>('/simulate/transient', { ...request, delivery: 'stream' }, { signal });
    return data;
  },
  async calibrate(request: CalibrationRequest, signal?: AbortSignal): Promise<CalibrationResponse> {
    const { data } = await client.post<CalibrationResponse>('/calibrate', request, { signal });
    return data;
  },
  async estimateCapacity(request: CapacityRequest, signal?: AbortSignal): Promise<CapacityResponse> {
    const { data } = await client.post<CapacityResponse>('/nova/capacity', request, { signal });
    return data;
  },
  async compareNominations(request: ComparisonRequest, signal?: AbortSignal): Promise<ComparisonResponse> {
    const { data } = await client.post<ComparisonResponse>('/nova/compare', request, { signal });
    return data;
  },
  async simulateContingency(request: ContingencyRequest, signal?: AbortSignal): Promise<ContingencyResponse> {
    const { data } = await client.post<ContingencyResponse>('/studies/n-1', request, { signal });
    return data;
  },
  async listRuns(signal?: AbortSignal): Promise<RunSummary[]> {
    const { data } = await client.get<RunSummary[]>('/runs', { signal });
    return data;
  },
  async readRun(runId: string, signal?: AbortSignal): Promise<Schema['ExportV2']> {
    const { data } = await client.get<Schema['ExportV2']>(`/runs/${encodeURIComponent(runId)}/export`, {
      headers: { Accept: exportMedia.json }, signal,
    });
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
  async listNetworkRevisions(networkId: string, before?: number, signal?: AbortSignal): Promise<NetworkRevisionHistory> {
    const { data } = await client.get<NetworkRevisionHistory>(`${networkPath(networkId)}/revisions`, {
      params: { before_revision_id: before }, signal,
    });
    return data;
  },
  async readNetworkRevision(networkId: string, revisionId: number, signal?: AbortSignal): Promise<NetworkRevisionView> {
    const { data } = await client.get<NetworkRevisionView>(`${networkPath(networkId)}/revisions/${revisionId}`, { signal });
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
      if (input.inlet_pressure_review) {
        body.set('inlet_pressure_review', new Blob(
          [JSON.stringify(input.inlet_pressure_review)], { type: 'application/json' },
        ));
      }
    } else if (input.format === 'tables') {
      for (const file of input.files) {
        if (body.has(file.name)) throw new Error(`Table en double · ${file.name}`);
        body.set(file.name, file);
      }
    } else {
      body.set('mapping', new Blob([JSON.stringify(input.mapping)], { type: 'application/json' }));
      body.set('nodes', input.nodes);
      body.set('edges', input.edges);
    }
    const { data } = await client.post<ImportReceipt>('/networks/import', body);
    return data;
  },
  async exportTables(networkId: string, input: Schema['TablesExport']): Promise<Blob> {
    try {
      const { data } = await client.post<Blob>(`${networkPath(networkId)}/tables`, input, {
        headers: { Accept: exportMedia.zip }, responseType: 'blob',
      });
      return data;
    } catch (error) {
      if (axios.isAxiosError(error) && error.response?.data instanceof Blob
          && error.response.data.type.includes('application/json')) {
        const { reason } = JSON.parse(await error.response.data.text());
        if (reason) throw new Error(reason);
      }
      throw error;
    }
  },
  async downloadRun(runId: string, format: ExportFormat): Promise<Blob> {
    const { data } = await client.get<Blob>(`/runs/${encodeURIComponent(runId)}/export`, {
      headers: { Accept: exportMedia[format] },
      responseType: 'blob',
    });
    return data;
  },
  async studyAvailability(runId: string, signal?: AbortSignal): Promise<StudyAvailability> {
    const response = await client.head(`/runs/${encodeURIComponent(runId)}/study`, {
      headers: { Accept: exportMedia.zip }, signal,
      validateStatus: status => status === 200 || status === 404,
    });
    if (response.status === 404) return 'absent';
    const media = String(response.headers['content-type'] ?? '').split(';', 1)[0].trim().toLowerCase();
    return media === exportMedia.zip ? 'available' : 'unknown';
  },
  async downloadStudy(runId: string): Promise<Blob> {
    try {
      const { data } = await client.get<Blob>(`/runs/${encodeURIComponent(runId)}/study`, {
        headers: { Accept: exportMedia.zip },
        responseType: 'blob',
      });
      return data;
    } catch (error) {
      if (axios.isAxiosError(error) && error.response?.status === 404) {
        throw new Error('Aucun dossier d’étude rejouable ne correspond à cette exécution.');
      }
      throw error;
    }
  },
  async replayStudy(archive: Blob, signal?: AbortSignal): Promise<TransientResponse> {
    const { data } = await client.post<TransientResponse>('/studies/replay', archive, {
      headers: { 'Content-Type': exportMedia.zip }, signal,
    });
    return data;
  },
  async matchStudy(runId: string, input: StudyMatchRequest, signal?: AbortSignal): Promise<StudyMatchReport> {
    const { data } = await client.post<StudyMatchReport>(
      `/runs/${encodeURIComponent(runId)}/study/match`, input, { signal },
    );
    return data;
  },
  async readSavedExport(archive: SavedExport | string): Promise<SavedExportView> {
    const { data } = await client.post<SavedExportView>('/exports/read', archive, {
      headers: { 'Content-Type': 'application/json' },
    });
    return data;
  },
};


export function connectTransient(
  ticket: StreamTicket,
  handle: (message: StreamMessage) => void,
  disconnected: () => void,
): WebSocket {
  const url = new URL(ticket.stream_path, window.location.origin);
  const expected = `/api/v2/runs/${encodeURIComponent(ticket.run_id)}/stream`;
  if (url.origin !== window.location.origin || url.pathname !== expected || url.search || url.hash) {
    throw new Error('Adresse inattendue pour le flux transitoire.');
  }
  url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:';
  const socket = new WebSocket(url);
  let terminalReceived = false;
  let rejected = false;
  let published = 0;
  let lastPublished: number | undefined;
  socket.onmessage = ({ data }: MessageEvent<string>) => {
    if (rejected || terminalReceived) return;
    try {
      const message = JSON.parse(data) as StreamMessage;
      if (message.run_id !== ticket.run_id) throw new Error('Exécution inattendue.');
      if (message.status === 'step_accepted') {
        const time = message.step?.time_s;
        if ('last_accepted_time_s' in message || !Number.isFinite(time) || time < 0 ||
            (lastPublished !== undefined && time <= lastPublished)) {
          throw new Error('Pas incohérent.');
        }
        handle(message);
        lastPublished = time;
        published++;
        return;
      }
      const last = message.last_accepted_time_s;
      const count = message.accepted_step_count;
      // Requested outputs can omit accepted steps, including the last one on failure.
      if (!['converged', 'not_converged', 'ill_posed'].includes(message.status) ||
          'step' in message ||
          (last !== null && (!Number.isFinite(last) || last < 0)) ||
          (lastPublished !== undefined && (last === null || last < lastPublished)) ||
          (count !== undefined && (!Number.isSafeInteger(count) || count < published ||
              (count === 0) !== (last === null)))) {
        throw new Error('Fin de calcul incohérente.');
      }
      handle(message);
      terminalReceived = true;
    } catch {
      rejected = true;
      socket.close();
    }
  };
  socket.onclose = () => {
    if (!terminalReceived) disconnected();
  };
  return socket;
}
