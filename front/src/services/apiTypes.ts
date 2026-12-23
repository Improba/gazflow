/** Contrats JSON échangés avec le serveur (`/api`). */
import type {
  DemandProfileDto,
  TimeseriesResultDto,
  WeatherStepDto,
} from 'src/utils/demandProfiles';

export interface GasCompositionDto {
  ch4: number;
  c2h6: number;
  co2: number;
  n2: number;
  h2: number;
}

export interface GasPropertiesDto {
  composition: GasCompositionDto;
  pcs_mj_per_nm3: number | null;
  pci_mj_per_nm3: number | null;
  wobbe_mj_per_nm3: number | null;
  warnings?: string[];
}

export interface PipeEquipmentDto {
  regulator_setpoint_bar?: number | null;
  regulator_delta_p_min_bar?: number | null;
  control_valve_cv?: number | null;
  control_valve_opening_pct?: number | null;
  delivery_min_pressure_bar?: number | null;
}

export interface NetworkPipeDto {
  id: string;
  from: string;
  to: string;
  kind: string;
  length_km: number;
  diameter_mm: number;
  equipment?: PipeEquipmentDto;
}

export interface NetworkResponse {
  active_dataset?: string;
  node_count: number;
  edge_count: number;
  gas: GasPropertiesDto;
  nodes: {
    id: string;
    x: number;
    y: number;
    lon: number | null;
    lat: number | null;
    height_m: number;
    pressure_fixed_bar: number | null;
    flow_min_m3s: number | null;
    flow_max_m3s: number | null;
  }[];
  pipes: NetworkPipeDto[];
}

export type NetworkTier = 'demo' | 'standard' | 'large' | 'x_large';

export interface NetworkInfoDto {
  id: string;
  tier: NetworkTier;
  node_count: number;
  recommended_demo: boolean;
}

export interface NetworksResponse {
  networks: NetworkInfoDto[];
  active: string;
}

export interface SelectNetworkResponse {
  active: string;
  node_count: number;
  edge_count: number;
}

export interface CapacityViolation {
  element_id: string;
  element_type: 'node' | 'pipe';
  bound_type: 'min' | 'max';
  limit: number;
  actual: number;
  margin: number;
}

export interface EquipmentState {
  pipe_id: string;
  kind: string;
  mode: 'active' | 'bypass';
}

// --- NoVa : diagnostics pression issus du scénario (Phase VII-bis → interface Natran) ---

export interface ScenarioPressureSlip {
  node_id: string;
  solved_pressure_bar: number;
  lower_bar: number | null;
  upper_bar: number | null;
  shortfall_bar: number;
  excess_bar: number;
  from_scenario_envelope: boolean;
}

export interface ScenarioPressureMargin {
  node_id: string;
  solved_pressure_bar: number;
  lower_bar: number | null;
  upper_bar: number | null;
  margin_lower_bar: number | null;
  margin_upper_bar: number | null;
  from_scenario_envelope: boolean;
}

export interface BoundaryPressureSupplyReport {
  node_id: string;
  required_lower_bar: number | null;
  solved_pressure_bar: number;
  max_upstream_pressure_bar: number;
  upstream_hops: number;
  supply_gap_bar: number;
}

export interface UpstreamHop {
  node_id: string;
  pressure_bar: number;
}

export interface SinkDiagnostic {
  node_id: string;
  trace: UpstreamHop[];
  max_upstream_pressure_bar: number;
  required_lower_bar: number | null;
  supply_gap_bar: number;
}

export type NovaCause =
  | 'Feasible'
  | 'PressureDeficit'
  | 'PressureExcess'
  | 'PressureReachability'
  | 'NotSolvedLocal'
  | 'ScaleNotAchieved';

export type NovaSolverSignature = 'NewtonPosthoc' | 'IpoptEscalation' | 'Unresolved';

export interface NovaVerdict {
  feasible: boolean;
  deficit_sinks: string[];
  cause: NovaCause;
  converged?: boolean;
  demand_scale_achieved?: number | null;
  residual_m3s?: number;
  iterations?: number;
  solver_signature?: NovaSolverSignature;
}

export interface NovaRunSummary {
  run_id: string;
  dataset_id: string;
  scenario_id: string | null;
  kind: string;
  created_ms: number;
  feasible: boolean | null;
  cause: string | null;
  solver_signature: string | null;
  solver_established: boolean | null;
}

export interface NovaRunCompact {
  run_id: string;
  dataset_id: string;
  scenario_id: string | null;
  kind: string;
  feasible: boolean | null;
  cause: string | null;
  deficit_sinks: string[];
  solver_signature: string | null;
  solver_established: boolean | null;
  demand_scale_achieved?: number | null;
  min_pressure_bar: number;
  max_pressure_bar: number;
  worst_shortfall_bar: number;
  worst_sink: string | null;
  deficit_details: {
    node_id: string;
    solved_pressure_bar: number;
    required_lower_bar: number | null;
    shortfall_bar: number;
  }[];
  limitations: string[];
}

export interface NovaRunState {
  run_id: string;
  dataset_id: string;
  scenario_id: string | null;
  kind: string;
  demands: Record<string, number>;
  pressures: Record<string, number>;
  flows: Record<string, number>;
  iterations: number;
  residual: number;
  warnings: string[];
  converged?: boolean;
  demand_scale_achieved?: number | null;
  pressure_slips: ScenarioPressureSlip[];
  pressure_margins: ScenarioPressureMargin[];
  boundary_supply: BoundaryPressureSupplyReport[];
  sink_diagnostics: SinkDiagnostic[];
  nova_verdict: NovaVerdict | null;
}

export interface NovaScenarioSummary {
  id: string;
  filename: string;
  relative_path: string;
  /** Origine : "bundled" (fichier .scn livré) ou "imported" (uploadée en base). */
  source?: 'bundled' | 'imported';
}

export interface SinkCapacityReport {
  sink_id: string;
  nominal_q_m3s: number;
  status?: 'resolved' | 'unresolved';
  max_feasible_q_m3s: number | null;
  feasible_fraction: number | null;
  pressure_lower_bar: number | null;
  pressure_at_max_bar: number | null;
  pressure_shortfall_bar: number | null;
  residual_at_max_m3s: number | null;
  bisection_steps: number;
  feasible_at_nominal: boolean | null;
}

export type CompressorMapMode = 'legacy' | 'measurement' | 'biquadratic';

export interface CompressorMapModeResponse {
  mode: CompressorMapMode;
}

export interface CompressorOperatingPoint {
  station_id: string;
  q_m3s: number;
  ratio: number;
  p_in_bar: number;
  p_out_bar: number;
}

export interface CompressorOperatingPointsResponse {
  points: CompressorOperatingPoint[];
}

export interface NovaCapacityRequest {
  scenario_id: string;
  sink_ids?: string[];
  bisection_steps?: number;
  robust_mode?: boolean;
  max_iter?: number;
  dataset_id?: string;
}

export interface NominationSolveOutcome {
  scenario_id: string;
  feasible: boolean;
  cause: 'Feasible' | 'PressureDeficit' | 'PressureReachability' | string;
  deficit_sinks: string[];
  pressures: Record<string, number>;
  flows: Record<string, number>;
  pressure_slips: ScenarioPressureSlip[];
  iterations: number;
  residual: number;
}

export interface CompareNominationsRequest {
  scenario_a_id: string;
  scenario_b_id: string;
  robust_mode?: boolean;
  max_iter?: number;
  tolerance?: number;
  dataset_id?: string;
}

export interface CompareNominationsResponse {
  scenario_a_id: string;
  scenario_b_id: string;
  outcome_a: NominationSolveOutcome;
  outcome_b: NominationSolveOutcome;
  delta_pressures: Record<string, number>;
  delta_flows: Record<string, number>;
  shared_deficit_sinks: string[];
  max_abs_delta_p_bar: number;
  max_abs_delta_q_m3s: number;
  nodes_compared: number;
  pipes_compared: number;
}

// --- Batch paramétrique ---

export interface CreateBatchRequest {
  name?: string;
  base_scenario_id: string;
  demand_scales?: number[];
  topology_scenario_ids?: (string | null)[];
  max_iter?: number;
  tolerance?: number;
}

export interface BatchCaseOutcome {
  label: string;
  demand_scale: number;
  topology_scenario_id: string | null;
  feasible: boolean;
  cause: string;
  deficit_sinks: string[];
  max_shortfall_bar: number;
  iterations: number;
  residual: number;
  error: string | null;
}

export interface BatchRunSummary {
  id: string;
  name: string;
  created_at_ms: number;
  status: string;
  case_count: number;
  feasible_count: number;
}

export interface BatchRunDetail {
  id: string;
  dataset_id: string;
  name: string;
  created_at_ms: number;
  status: string;
  base_scenario_id: string;
  cases: BatchCaseOutcome[];
}

export type { DemandProfileDto, TimeseriesResultDto, WeatherStepDto };

export interface SimulationResult {
  pressures: Record<string, number>;
  flows: Record<string, number>;
  iterations: number;
  residual: number;
  capacity_violations?: CapacityViolation[];
  adjusted_demands?: Record<string, number>;
  active_bounds?: string[];
  objective_value?: number;
  outer_iterations?: number;
  infeasibility_diagnostic?: string | null;
  equipment_states?: EquipmentState[];
  warnings?: string[];
  converged?: boolean;
  demand_scale_achieved?: number;
  // NoVa (présents si un scenario_id a été fourni au démarrage de la simulation)
  pressure_slips?: ScenarioPressureSlip[];
  pressure_margins?: ScenarioPressureMargin[];
  boundary_supply?: BoundaryPressureSupplyReport[];
  sink_diagnostics?: SinkDiagnostic[];
  nova_verdict?: NovaVerdict;
}

export interface TimeseriesRequest {
  profiles: Record<string, DemandProfileDto>;
  weather: WeatherStepDto[];
  max_iter?: number;
  tolerance?: number;
  warm_start?: boolean;
}

export type ContingencyScope = 'all' | 'sources_only' | 'custom';

export type ContingencyAction =
  | 'remove_pipe'
  | 'close_valve'
  | 'close_pipe'
  | 'disable_source';

export type ContingencyElementType = 'compressor' | 'pipe' | 'source';

export interface ContingencyCase {
  element_id: string;
  element_type: ContingencyElementType;
  action: ContingencyAction;
}

export interface PressureViolation {
  node_id: string;
  pressure_bar: number;
  threshold_bar: number;
  deficit_bar: number;
}

export interface ContingencyResult {
  case: ContingencyCase;
  converged: boolean;
  min_pressure_bar: number;
  /** Absent des rapports où la liste est vide : passer par `violationsOf`. */
  violations?: PressureViolation[];
  solver_result?: SimulationResult | null;
}

export interface ContingencyReport {
  results: ContingencyResult[];
  red_cases: ContingencyCase[];
  green_cases: ContingencyCase[];
  unresolved_cases?: ContingencyCase[];
}

export interface ContingencyRequest {
  scope: ContingencyScope;
  demands?: Record<string, number>;
  /** Identifiant de nomination NoVa — charge les demandes du scénario sans modifier la topologie. */
  scenario_id?: string;
  custom_cases?: ContingencyCase[];
  dataset_id?: string;
}

export interface ImportPreviewNodeDto {
  id: string;
  lon: number;
  lat: number;
  role: string;
}

export interface ImportPreviewPipeDto {
  id: string;
  from: string;
  to: string;
}

export interface ImportPreviewGeometryDto {
  nodes: ImportPreviewNodeDto[];
  pipes: ImportPreviewPipeDto[];
}

export interface ImportNetworkResponse {
  network_id: string;
  node_count: number;
  edge_count: number;
  active: boolean;
  validate_only: boolean;
  preview?: ImportPreviewGeometryDto | null;
}

export interface NetworkMutationResponse {
  node_count: number;
  edge_count: number;
}

export interface CreateNodeRequest {
  id: string;
  x: number;
  y: number;
  lon?: number;
  lat?: number;
  height_m?: number;
  pressure_fixed_bar?: number;
}

export interface UpdateNodeRequest {
  x?: number;
  y?: number;
  lon?: number | null;
  lat?: number | null;
  height_m?: number;
  pressure_fixed_bar?: number | null;
}

export interface CreatePipeRequest {
  id: string;
  from: string;
  to: string;
  kind: string;
  length_km: number;
  diameter_mm: number;
  equipment?: PipeEquipmentDto;
}

export interface UpdatePipeRequest {
  from?: string;
  to?: string;
  kind?: string;
  length_km?: number;
  diameter_mm?: number;
  equipment?: PipeEquipmentDto;
}

export interface ImportNetworkRequest {
  format: 'geojson' | 'csv' | 'shapefile';
  name?: string;
  mapping_yaml: string;
  nodes_geojson?: string;
  pipes_geojson?: string;
  network_geojson?: string;
  nodes_csv?: string;
  pipes_csv?: string;
  nodes_shp_b64?: string;
  nodes_dbf_b64?: string;
  pipes_shp_b64?: string;
  pipes_dbf_b64?: string;
  validate_only?: boolean;
  activate?: boolean;
  default_demands?: Record<string, number>;
  gas_composition?: GasCompositionDto;
}

export type CalibrationStrategy = 'global' | 'per_pipe';

export type CalibrationParameter =
  | { kind: 'global_roughness_factor'; factor: number }
  | { kind: 'per_pipe_roughness_multiplier'; multipliers: Record<string, number> }
  | { kind: 'demand_scale'; node_id: string; factor: number };

export interface CalibrationRequest {
  measurements_csv: string;
  strategy?: CalibrationStrategy;
  demands?: Record<string, number>;
}

export interface CalibrationReport {
  params_before: CalibrationParameter;
  params_after: CalibrationParameter;
  rmse: number;
  r_squared: number;
  residuals: number[];
}

/** Aligné sur `solver/transient/events.rs` (`#[serde(tag = "type")]`). */
export type TransientEventDto =
  | { type: 'valve_close'; time_s: number; pipe_id: string }
  | { type: 'demand_change'; time_s: number; node_id: string; demand_m3s: number }
  | { type: 'regulator_setpoint'; time_s: number; pipe_id: string; setpoint_bar: number };

export interface TransientStepDto {
  time_s: number;
  demands: Record<string, number>;
  pressures: Record<string, number>;
  flows: Record<string, number>;
  flows_in?: Record<string, number>;
  flows_out?: Record<string, number>;
  iterations: number;
  residual: number;
  /** False when the PDE Picard step did not converge (defaults to true for quasi-steady). */
  converged?: boolean;
  linepack_kg: number;
  linepack_delta_kg: number;
}

export interface TransientResultDto {
  steps: TransientStepDto[];
  total_iterations: number;
  limitation: string;
}

export type TransientMode = 'quasi_steady' | 'pde';

export interface TransientRequest {
  initial_demands?: Record<string, number>;
  events: TransientEventDto[];
  duration_s: number;
  dt_s: number;
  gas_composition?: GasCompositionDto;
  mode?: TransientMode;
  n_cells_per_pipe?: number;
  adaptive_dt?: boolean;
  initial_pressures?: Record<string, number>;
  picard_relax?: number;
}

export interface ScenarioSummary {
  id: string;
  name: string;
  created_at_ms: number;
  node_delta: number;
  pipe_delta: number;
}

export interface ScenarioDetail {
  id: string;
  name: string;
  created_at_ms: number;
  diff: unknown;
}

export interface CreateScenarioRequest {
  name: string;
}

export interface ApplyScenarioResponse {
  scenario_id: string;
  node_count: number;
  edge_count: number;
  nodes: NetworkResponse['nodes'];
  pipes: NetworkPipeDto[];
}

export interface CompareScenariosRequest {
  scenario_a_id?: string;
  scenario_b_id?: string;
  demands?: Record<string, number>;
}

export interface CompareSummary {
  max_abs_delta_p_bar: number;
  max_abs_delta_q_m3s: number;
  nodes_compared: number;
  pipes_compared: number;
}

export interface CompareScenariosResponse {
  scenario_a_id: string | null;
  scenario_b_id: string | null;
  pressures_a: Record<string, number>;
  pressures_b: Record<string, number>;
  flows_a: Record<string, number>;
  flows_b: Record<string, number>;
  delta_pressures: Record<string, number>;
  delta_flows: Record<string, number>;
  summary: CompareSummary;
}

export type ExportKind = 'steady' | 'constrained' | 'timeseries';

export interface ExportSummary {
  id: string;
  network_id: string;
  created_ms: number;
  kind: ExportKind;
}
