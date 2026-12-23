import axios from 'axios';

import type {
  ApplyScenarioResponse,
  BatchRunDetail,
  BatchRunSummary,
  CalibrationReport,
  CalibrationRequest,
  CompareNominationsRequest,
  CompareNominationsResponse,
  CompareScenariosRequest,
  CompareScenariosResponse,
  CompressorMapMode,
  CompressorMapModeResponse,
  CompressorOperatingPointsResponse,
  ContingencyReport,
  ContingencyRequest,
  CreateBatchRequest,
  CreateNodeRequest,
  CreatePipeRequest,
  CreateScenarioRequest,
  ExportSummary,
  GasCompositionDto,
  GasPropertiesDto,
  ImportNetworkRequest,
  ImportNetworkResponse,
  NetworkMutationResponse,
  NetworkResponse,
  NetworksResponse,
  NovaCapacityRequest,
  NovaRunCompact,
  NovaRunState,
  NovaRunSummary,
  NovaScenarioSummary,
  ScenarioDetail,
  ScenarioSummary,
  SelectNetworkResponse,
  SimulationResult,
  SinkCapacityReport,
  TimeseriesRequest,
  TimeseriesResultDto,
  TransientRequest,
  TransientResultDto,
  UpdateNodeRequest,
  UpdatePipeRequest,
} from './apiTypes';

export type * from './apiTypes';
export * from './gasComposition';

const client = axios.create({ baseURL: '/api' });

export const api = {
  async getNetwork(): Promise<NetworkResponse> {
    const { data } = await client.get<NetworkResponse>('/network');
    return data;
  },

  async getNetworks(): Promise<NetworksResponse> {
    const { data } = await client.get<NetworksResponse>('/networks');
    return data;
  },

  async selectNetwork(datasetId: string): Promise<SelectNetworkResponse> {
    const { data } = await client.post<SelectNetworkResponse>('/network', {
      dataset_id: datasetId,
    });
    return data;
  },

  async importNetwork(payload: ImportNetworkRequest): Promise<ImportNetworkResponse> {
    const { data } = await client.post<ImportNetworkResponse>('/import', payload);
    return data;
  },

  async updateGasComposition(
    composition: GasCompositionDto,
  ): Promise<GasPropertiesDto> {
    const { data } = await client.patch<GasPropertiesDto>('/network/gas-composition', {
      gas_composition: composition,
    });
    return data;
  },

  async simulate(): Promise<SimulationResult> {
    const { data } = await client.get<SimulationResult>('/simulate');
    return data;
  },

  async simulateTimeseries(payload: TimeseriesRequest): Promise<TimeseriesResultDto> {
    const { data } = await client.post<TimeseriesResultDto>('/simulate/timeseries', payload);
    return data;
  },

  async runContingency(payload: ContingencyRequest): Promise<ContingencyReport> {
    const { data } = await client.post<ContingencyReport>('/contingency', payload);
    return data;
  },

  async exportContingency(
    payload: ContingencyRequest,
    format: 'xlsx' | 'csv' = 'xlsx',
  ): Promise<Blob> {
    const { data } = await client.post<Blob>('/contingency/export', payload, {
      params: { format },
      responseType: 'blob',
    });
    return data;
  },

  async calibrate(payload: CalibrationRequest): Promise<CalibrationReport> {
    const { data } = await client.post<CalibrationReport>('/calibrate', payload);
    return data;
  },

  async simulateTransient(payload: TransientRequest): Promise<TransientResultDto> {
    const { data } = await client.post<TransientResultDto>('/simulate/transient', payload);
    return data;
  },

  async listScenarios(): Promise<ScenarioSummary[]> {
    const { data } = await client.get<ScenarioSummary[]>('/scenarios');
    return data;
  },

  async createScenario(payload: CreateScenarioRequest): Promise<ScenarioDetail> {
    const { data } = await client.post<ScenarioDetail>('/scenarios', payload);
    return data;
  },

  async deleteScenario(id: string): Promise<void> {
    await client.delete(`/scenarios/${encodeURIComponent(id)}`);
  },

  async applyScenario(id: string): Promise<ApplyScenarioResponse> {
    const { data } = await client.post<ApplyScenarioResponse>(
      `/scenarios/${encodeURIComponent(id)}/apply`,
    );
    return data;
  },

  async compareScenarios(payload: CompareScenariosRequest): Promise<CompareScenariosResponse> {
    const { data } = await client.post<CompareScenariosResponse>('/simulate/compare', payload);
    return data;
  },

  async listExports(): Promise<ExportSummary[]> {
    const { data } = await client.get<ExportSummary[]>('/exports');
    return data;
  },

  async downloadExport(id: string, format = 'json'): Promise<Blob> {
    const { data } = await client.get<Blob>(`/exports/${encodeURIComponent(id)}/download`, {
      params: { format },
      responseType: 'blob',
    });
    return data;
  },

  async exportSimulation(
    simulationId: string,
    format: 'json' | 'csv' | 'zip' | 'xlsx',
  ): Promise<Blob> {
    const { data } = await client.get<Blob>(`/export/${encodeURIComponent(simulationId)}`, {
      params: { format },
      responseType: 'blob',
    });
    return data;
  },

  async createNode(payload: CreateNodeRequest): Promise<NetworkMutationResponse> {
    const { data } = await client.post<NetworkMutationResponse>('/network/nodes', payload);
    return data;
  },

  async updateNode(id: string, payload: UpdateNodeRequest): Promise<NetworkMutationResponse> {
    const { data } = await client.put<NetworkMutationResponse>(
      `/network/nodes/${encodeURIComponent(id)}`,
      payload,
    );
    return data;
  },

  async deleteNode(id: string): Promise<NetworkMutationResponse> {
    const { data } = await client.delete<NetworkMutationResponse>(
      `/network/nodes/${encodeURIComponent(id)}`,
    );
    return data;
  },

  async createPipe(payload: CreatePipeRequest): Promise<NetworkMutationResponse> {
    const { data } = await client.post<NetworkMutationResponse>('/network/pipes', payload);
    return data;
  },

  async updatePipe(id: string, payload: UpdatePipeRequest): Promise<NetworkMutationResponse> {
    const { data } = await client.put<NetworkMutationResponse>(
      `/network/pipes/${encodeURIComponent(id)}`,
      payload,
    );
    return data;
  },

  async deletePipe(id: string): Promise<NetworkMutationResponse> {
    const { data } = await client.delete<NetworkMutationResponse>(
      `/network/pipes/${encodeURIComponent(id)}`,
    );
    return data;
  },

  async listNovaScenarios(datasetId?: string): Promise<NovaScenarioSummary[]> {
    const { data } = await client.get<NovaScenarioSummary[]>('/nova/scenarios', {
      params: datasetId ? { dataset_id: datasetId } : undefined,
    });
    return data;
  },

  async runNovaCapacity(payload: NovaCapacityRequest): Promise<SinkCapacityReport[]> {
    const { data } = await client.post<SinkCapacityReport[]>('/nova/capacity', payload);
    return data;
  },

  async importNovaNomination(payload: {
    filename: string;
    xml: string;
    dataset_id?: string;
  }): Promise<NovaScenarioSummary> {
    const { data } = await client.post<NovaScenarioSummary>('/nova/nominations', payload);
    return data;
  },

  async saveReducedNovaNomination(payload: {
    base_scenario_id: string;
    reduced_demands: Record<string, number>;
    filename?: string;
  }): Promise<NovaScenarioSummary> {
    const { data } = await client.post<NovaScenarioSummary>('/nova/nominations/reduced', payload);
    return data;
  },

  async deleteNovaNomination(id: string): Promise<void> {
    await client.delete(`/nova/nominations/${encodeURIComponent(id)}`);
  },

  async listNovaRuns(): Promise<NovaRunSummary[]> {
    const { data } = await client.get<NovaRunSummary[]>('/nova/runs');
    return data;
  },

  async getNovaRun(id: string): Promise<NovaRunCompact> {
    const { data } = await client.get<NovaRunCompact>(`/nova/runs/${encodeURIComponent(id)}`);
    return data;
  },

  async getNovaRunState(id: string): Promise<NovaRunState> {
    const { data } = await client.get<NovaRunState>(
      `/nova/runs/${encodeURIComponent(id)}/state`,
    );
    return data;
  },

  async applyNovaRun(id: string): Promise<NovaRunState> {
    const { data } = await client.post<NovaRunState>(
      `/nova/runs/${encodeURIComponent(id)}/apply`,
    );
    return data;
  },

  async compareNovaNominations(
    payload: CompareNominationsRequest,
  ): Promise<CompareNominationsResponse> {
    const { data } = await client.post<CompareNominationsResponse>('/nova/compare', payload);
    return data;
  },

  async createBatchRun(payload: CreateBatchRequest): Promise<BatchRunDetail> {
    const { data } = await client.post<BatchRunDetail>('/batch/runs', payload);
    return data;
  },

  async listBatchRuns(): Promise<BatchRunSummary[]> {
    const { data } = await client.get<BatchRunSummary[]>('/batch/runs');
    return data;
  },

  async getBatchRun(id: string): Promise<BatchRunDetail> {
    const { data } = await client.get<BatchRunDetail>(`/batch/runs/${encodeURIComponent(id)}`);
    return data;
  },

  async deleteBatchRun(id: string): Promise<void> {
    await client.delete(`/batch/runs/${encodeURIComponent(id)}`);
  },

  async getCompressorMapMode(): Promise<CompressorMapModeResponse> {
    const { data } = await client.get<CompressorMapModeResponse>('/compressor/map-mode');
    return data;
  },

  async setCompressorMapMode(mode: CompressorMapMode): Promise<CompressorMapModeResponse> {
    const { data } = await client.put<CompressorMapModeResponse>('/compressor/map-mode', { mode });
    return data;
  },

  async getCompressorOperatingPoints(): Promise<CompressorOperatingPointsResponse> {
    const { data } = await client.get<CompressorOperatingPointsResponse>(
      '/compressor/operating-points',
    );
    return data;
  },
};
