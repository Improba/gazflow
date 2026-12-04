import type { SinkCapacityReport } from 'src/services/api';

/** Un point à débit nominal nul est déjà coupé. */
const NOMINAL_Q_EPS_M3S = 1e-12;

type CapacityReductionInput = Pick<
  SinkCapacityReport, 'status' | 'feasible_fraction' | 'nominal_q_m3s' | 'max_feasible_q_m3s'
>;

export function needsCapacityReduction<T extends CapacityReductionInput>(
  report: T,
): report is T & { max_feasible_q_m3s: number } {
  return report.status !== 'unresolved'
    && report.max_feasible_q_m3s != null
    && report.feasible_fraction != null
    && report.nominal_q_m3s > NOMINAL_Q_EPS_M3S
    && report.feasible_fraction < 1;
}

export function formatCapacityFraction(report: SinkCapacityReport): string {
  return report.status === 'unresolved' || report.feasible_fraction == null
    ? 'Non résolu'
    : `${Math.round(report.feasible_fraction * 100)} %`;
}
