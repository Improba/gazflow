# L6. Storage in short pipes

## Decision

A physical pipe discretized into a single cell can use a quasi-steady momentum equation. The pressure loss law retains exponential fitting for elevation and averages friction contributions from both ports. The continuity balance retains the physical volume `A L` and the two half-volumes used by the box scheme. For signed port flows `m_in` and `m_out`, backward Euler imposes

```text
M = A L (rho_in + rho_out) / 2
(M_new - M_previous) / dt = m_in_new - m_out_new
```

The ideal `ShortPipe` connector equates the pressures at its two nodes and has zero volume. A meshed short pipe remains a physical pipe. Port flows remain two distinct quantities in the conservative balance. [Plan §4.3 and §L6](../../plans/plan-noyau-v2.md) · [Network box discretization, Fokken et al., §3.2](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0)

## Verification

In a short ideal gas cell, a pressure increase of 75,000 Pa at 300 K raises density by 0.5 kg/m³ for the synthetic gas `Rₛ=500 J/(kg·K)`. The reference test prescribes the manually calculated inflow for a closed end and checks linepack. When both ports are closed, the same rise produces a continuity residual equal to the required filling flow. At constant pressure and flow, the initial mass remains trapped. [Short-cell regression test](../../../back/crates/gazflow-core/tests/transient_box.rs)
