/**
 * Contrats JSON du réseau et du résultat de simulation affichés par la carte.
 *
 * Reste de l'ancienne couche REST v1, retirée : seuls les types encore lus
 * par les magasins `network` et `simulate` et par la coloration NoVa sont gardés.
 */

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

// --- NoVa : diagnostics pression issus du scénario (Phase VII-bis) ---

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
