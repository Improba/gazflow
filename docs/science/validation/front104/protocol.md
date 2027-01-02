# Spatial resolution of transported energy and pressure

## Question and prediction before evaluation

Reuse the [101 reversal](../../model/coupling101.md), including geometry,
boundary data, ideal gas, constant cp and all four inlet states. Keep
the existing Correct replay, implicit Euler, transport and closure.
For 1, 4, 8, 16, 32 and 64 equal cells, take 16, 32 and 64 equal
steps over 10 s. Change one axis at a time. At each resolution start
from the corresponding stationary grid. Preserve every refusal. This
is a development study on one geometry, not a transfer qualification.

In a rigid horizontal pipe containing segregated parcels, the volume
integral of ideal pressure is Σ m R T. Assign each parcel overlap to
a hydraulic cell using the same normalized cumulative inventory as the
transport field. With equal cell volumes Vᵢ measure in Pa

    Dᵢ = mean hydraulic pressure − Σ m R T / Vᵢ
    Cᵢ = (Σ m R T − Σ m R × Σ m T / Σ m) / Vᵢ.

A product of separately averaged properties omits Cᵢ. Only a cell
straddling both gases needs a composition covariance on this idealized
front. Its contribution to the pipe mean should decay with cell size
once resolved. Neither a monotone sequence nor decay of the worst
local error follows. Dᵢ + Cᵢ can also include other effects such as
pressure work, coupling lag and storage. Measure their combined size.
Check the integrated D against the separate whole-pipe parcel integral
from 101 within its existing 1e-5 Pa arithmetic budget.

## Decision and controls

Measure the final mean pressure gap E to the segregated slow-fill limit
and D, the largest absolute D and E during the fill, the final mean
absolute Cᵢ, maximum absolute Dᵢ and Dᵢ + Cᵢ, number of cells containing
both gases, pressure spread, numerical factorizations and inverse CFL
floor. At 64 steps predict lower absolute D and E for 64 cells than
for one in all three blends. Compare steps at fixed resolution.
Retain the 1 kPa synthetic margin from 101 for both final D and E.
Check every accepted step for mass, component and energy balance as
in 101. Report separately the drift in parcel internal energy relative
to the prescribed inlet enthalpy, Σ m (cp − R) T minus its initial
value and injected enthalpy. It differs from the original hydraulic
ledger by V ΔD. It is not a second independent conservation test.

The decision is whether more cells alone justify confidence in a
10 mbar pressure difference. Report peak errors even if final errors
cancel. The slow-fill reference neglects finite wave travel, gradients
and kinetic energy. Its discrepancy is not an estimate of field error.
No default change, case-specific multiplier or replacement mixing law.
