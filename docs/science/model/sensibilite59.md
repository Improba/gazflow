# Sensitivity of the mass coupling to the molar masses of sources.

In the [predictive coupling](06a-transient-quality-coupling.md#predict-composition), each stage compares the flow rates used to move lots against those obtained by hydraulic resolution. For each pipe node, the [correction indicator](../../../back/crates/gazflow-core/src/transient/quality/prediction.rs) is equal to

$$ e = \left(\frac{w_{\max}}{w_{\min}} - 1\right) \frac{(q_{\rm résolu} - q_{\rm prédit})\,\tau}{m_{\min}}. $$

The flows are in kg/s, the prediction duration $\tau$ is in seconds, and $m_{\min}$ is the smallest adjacent linepack predicted, in kg. The weight $w$ equals the molar mass $M$ at common temperature or $M/T$ with thermal transport. The extrema cover the lots and the two nodes of the pipe. When one end begins to receive gas, the calculation extends the extrema to the nodes, lots, and active injections in the network.

The [correction loop](../../../back/crates/gazflow-core/src/transient/study/coupling.rs) stops if the maximum of $|e|$ is less than or equal to $10^{-5}$. The criterion estimates the density contrast via the ideal gas law. It neither bounds the volumetric mass deviation from the real equation of state nor the pressure error. For example, two sources with the same molar mass may have different pseudo-critical properties.

## Choice of masses and permutation control

The [transport constituents](../../../back/crates/gazflow-core/src/quality/constituents.rs) fix $M=\sum_k x_k M_k$. A cell represents a species for a GERG recipe and a source for a gas described by global properties (`SourceGas`). Previously, the indicator always assigned GERG masses to the cells. Thus, the second source received the molar mass of nitrogen for this single calculation. The transport of matter quantities already used source masses.

Test `sensitivity_follows_source_masses_when_slots_are_permuted` takes an inventory of 1 kg, a duration of 1 s, and a flow rate correction of 0.0001 kg/s. For two gases of 18 and 18.9 g/mol, both ends must yield $0{,}05\times 10^{-4}=5\times 10^{-6}$. The test swaps the second source with a third and verifies this value for an already fed input and for a new input. With the old masses, the same cells gave approximately $7{,}46\times 10^{-5}$ and $1{,}74\times 10^{-4}$, on the other side of the threshold.

## Rounding during lot fusion

Test `classes75` from nomination 1590, with class widths of $10^{-4}$ and a capacity of 8,192 lots, stopped at `pipe_409` between 28,527,395975290 and 28, 536,041950555 s. The displayed sum is 1,000000000001. In double precision, its deviation from one is approximately $1{,}000089\times10^{-12}$, above the threshold of $10^{-12}$. The trace does not contain the two compositions that preceded the rejection.

The [fusion test](../../../back/crates/gazflow-core/src/quality/batches.rs) reproduces this numerical case with two synthetic compositions from three sources, with masses of 3 and 1 kg respectively. The sum of the fractions of each of the two lots is 1,0000000000009999. Direct interpolation of the fractions rounds the sum to the next floating-point value, outside tolerance.

For an isothermal fusion with reduction, if and only if this interpolation fails on the sum, the engine recalculates molar concentrations per kilogram from the two lots. For each constituent $k$,

$$ c_k=\frac{m_a}{m_a+m_b}\frac{x_{a,k}}{M_a} +\frac{m_b}{m_a+m_b}\frac{x_{b,k}}{M_b}, \qquad x_k=\frac{c_k}{\sum_j c_j}. $$

Each mass fraction is calculated separately to preserve traces. The resulting lot retains mass $m_a+m_b$ and matter quantities $(m_a+m_b)c_k$, rounded to the nearest value. The test verifies both arrival orders and each molar inventory. The provided recipes remain intact. Fraction validation, class checks, and protected thresholds remain in effect. This rollback preserves the previous calculation for all valid interpolations.

## Spatial refinement of composition classes

The [parcel reduction](../../../back/crates/gazflow-core/src/quality/transport.rs) compares, for each molar fraction $x_i$, the indices $\lfloor x_i / w \rfloor$ of the two candidate lots to be merged. The Rust `TransportState::enable_refined_parcel_reduction` method accepts the global policy and a `ParcelRefinement` containing a non-empty set of storage pipes and an integer $n \geq 2$. On these pipes, the width is $w/n$. Elsewhere, it remains $w$. The option is disabled by default. Capacity, protected delivery thresholds, origin rules, and molar quantity calculations are shared. An unknown pipe or a width below the machine epsilon triggers a rejection.

The restart records both parameters and prohibits changing the already applied policy. Enabling refinement during computation would not allow separating already merged lots. To compare two policies, start from the same initial gas distribution.

The [transport test](../../../back/crates/gazflow-core/tests/transient_transport.rs) injects two lots at 20.15 % and 20.35 % of H₂ in two parallel pipes. At a flow rate of 1 kg/s in 8 kg of gas, the first impulse arrives after 8 s. The refined pipe maintains its composition, including after restart. The [benchmark 1590](../validation/transient/c05/pilotage60/README.md) then measures the pressure deviations across the network. The selection of the pipes belongs to the test protocol and depends on the scenario.

## Reproducibility

The sensitivity correction applies to transient simulations with `SourceGas` and `composition_coupling = "predicted"`. It can modify the number of corrections, their weighting, the retained time steps, and the lot history. The merging rule, thresholds, and transport balances remain unchanged. The results from [nomination 1590](../validation/transient/c05/fenetre59/README.md) obtained before the correction remain attached to their solver. To isolate the effect of the change, replay both grids from the beginning using the same corrected solver while preserving controls and fusion classes. A restart on an earlier state conserves the effects of prior choices. The permutation test alone quantifies no gain in pascals on this network.

Starting from the root of the depot, execute the following checks.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --lib sensitivity_follows_source_masses_when_slots_are_permuted
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --lib reduced_merge_rebuilds_moles_if_interpolation_exhausts_sum_tolerance
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_global_gas --test transient_composition_prediction \
  --test transient_quality_coupling --test transient_transport
```
