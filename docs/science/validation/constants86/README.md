# Review of numerical constants

This inventory covers named Rust scalar constants in the core and the
numeric defaults of `SolverOptions` and `StepControl`. It includes
instrumentation and optional features. Expressions are copied from source,
without evaluating or rounding them. Paths start at
[the core source directory](../../../../back/crates/gazflow-core/src).
Each section identifies the reason to revisit a value. Entries are review
records, not additional configuration knobs.

Run `python3 -B docs/science/validation/constants86/audit.py` from the
repository root. A new, removed or changed declaration requires review of
the corresponding row. No automatic update changes a solver value.
[Extraction tests](test_audit.py) cover missing, duplicate and changed rows.

## Scope of the review

The [scanner](audit.py) recognizes ordinary integer and floating-point
`const` declarations with explicit primitive types and numeric literals in
the two named default implementations. It skips dedicated test sources
and the two inline test sections with numeric fixtures. This is a source
inventory, not an AST or an audit of every literal. Macro expansion,
unnamed coefficients inside expressions, array data such as GERG
coefficients and non-core services are outside this check. One example requiring separate analysis is the order-dependent
exponent for step resizing. In particular, passing this audit provides no
evidence of accuracy on a new network.

## User-controlled solver and time defaults

Values in [options.rs](../../../../back/crates/gazflow-core/src/options.rs)
are starting settings. The nonlinear residual, normalized correction and
continuity test are joint algebraic stopping conditions. The adaptive error
uses absolute SI scales plus a relative term. At zero flow, the absolute
term dominates. Neither test bounds peak pressure or inventory error.
Compare transformed problems at both fixed SI budgets and similar
dimensionless resolution.

| Module | Name | Type | Expression |
|---|---|---|---|
| `options.rs` | `StepControl.min_seconds` | `default` | `0.1` |
| `options.rs` | `StepControl.max_seconds` | `default` | `300.0` |
| `options.rs` | `StepControl.max_step_ratio` | `default` | `2.0` |
| `options.rs` | `StepControl.relative_tolerance` | `default` | `1e-4` |
| `options.rs` | `StepControl.absolute_density_kg_m3` | `default` | `1e-6` |
| `options.rs` | `StepControl.absolute_flow_kg_s` | `default` | `1e-6` |
| `options.rs` | `StepControl.absolute_temperature_k` | `default` | `1e-3` |
| `options.rs` | `SolverOptions.relative_tolerance` | `default` | `1e-8` |
| `options.rs` | `SolverOptions.continuity_tolerance` | `default` | `1e-12` |
| `options.rs` | `SolverOptions.ncp_switch_residual` | `default` | `1e-4` |
| `options.rs` | `SolverOptions.max_iterations` | `default` | `80` |

## Newton, initialization and mode selection

The [assembled system](../../../../back/crates/gazflow-core/src/assembly/system.rs)
normalizes pressure and flow. A minimum reference flow introduces a scale
at small loads. The slope ceiling regularizes only the cold-start linear
resistance. The station margin and switch limits control cycling near zero.
Backtracking, stalled progress and factor reuse are work policies. A
failed attempt must remain visible. The optional D14 update counter is
instrumentation only. The NLP power scale and pressure preference belong
to optimization. They must never decide whether a hydraulic replay passes.
See [Newton](../../model/07-numerics.md) and the [scaling protocol](../generated78/protocol88.md).

| Module | Name | Type | Expression |
|---|---|---|---|
| `assembly/system/nlp/problem.rs` | `PRESSURE_PREFERENCE_WEIGHT` | `f64` | `1e-8` |
| `assembly/system/nlp.rs` | `POWER_PER_FLOW_SCALE_J_KG` | `f64` | `100_000.0` |
| `assembly/system.rs` | `MIN_FLOW_SCALE_KG_S` | `f64` | `1.0` |
| `assembly/system.rs` | `MASS_NORM_FLOOR` | `f64` | `1e-3` |
| `assembly/system.rs` | `INITIAL_SLOPE_CEILING` | `f64` | `-1e-8` |
| `steady/newton/policy.rs` | `EXTRA_UPDATES` | `u32` | `8` |
| `steady/newton/scaling.rs` | `CORRECTION_ROUNDOFF` | `f64` | `8.0 * f64::EPSILON` |
| `steady/newton.rs` | `ARMIJO` | `f64` | `1e-4` |
| `steady/newton.rs` | `MAX_BACKTRACKS` | `usize` | `32` |
| `steady/newton.rs` | `STAGNANT_PROGRESS` | `f64` | `1e-3` |
| `steady/newton.rs` | `MAX_STAGNANT_STEPS` | `u32` | `3` |
| `steady/newton.rs` | `MAX_REUSED_STEP_RATIO` | `f64` | `1.5` |
| `steady/newton.rs` | `MAX_REUSED_SCALE_RATIO` | `f64` | `1.25` |
| `steady/newton.rs` | `MIN_MODIFIED_NEWTON_CONTRACTION_SQUARED` | `f64` | `0.25` |
| `steady/ptc.rs` | `INITIAL_STEP` | `f64` | `1.0` |
| `steady/ptc.rs` | `STAGE_ITERATIONS` | `u32` | `6` |
| `steady/ptc.rs` | `MAX_REJECTIONS` | `usize` | `8` |
| `steady/station_modes.rs` | `REOPEN_RELATIVE_MARGIN` | `f64` | `1e-6` |
| `steady/station_modes.rs` | `MAX_MODE_SWITCHES` | `usize` | `32` |

## Time integration coefficients

These follow from the temporal formulas. Altering them changes the
method. Verify stage truncation and the order for smooth forcing with
[manufactured states](../manufactured92/protocol.md) and the
[separate radial model](../../model/radial59.md).

| Module | Name | Type | Expression |
|---|---|---|---|
| `thermal/multilayer/time.rs` | `GAMMA` | `f64` | `1.0 - std::f64::consts::FRAC_1_SQRT_2` |
| `thermal/multilayer/time.rs` | `BETA` | `f64` | `(1.0 - GAMMA) / GAMMA` |
| `transient/integrator.rs` | `TR_BDF2_GAMMA` | `f64` | `2.0 - std::f64::consts::SQRT_2` |
| `transient/integrator.rs` | `IMPLICIT_WEIGHT` | `f64` | `TR_BDF2_GAMMA / 2.0` |
| `transient/integrator.rs` | `INITIAL_BDF_WEIGHT` | `f64` | `-(1.0 - TR_BDF2_GAMMA) * (1.0 - TR_BDF2_GAMMA) / (TR_BDF2_GAMMA * (2.0 - TR_BDF2_GAMMA))` |
| `transient/step_control/error.rs` | `EXPLICIT_WEIGHT` | `f64` | `std::f64::consts::SQRT_2 / 4.0` |

## Mesh, step selection and discontinuities

The inverse Courant floor is a constraint on this discretization.
The relative headroom above it is empirical. Its historical scale came
from one large network. The additional roundoff allowance depends on the
absolute time. Do not equate either with an error bound. Proposal safety
affects growth, not the unit acceptance threshold. The front thresholds
and Euler cap are heuristics. The [pressure jump study](../front90/protocol.md)
tests their sensitivity. The station retry cap bounds work and must
produce a refusal on exhaustion.

| Module | Name | Type | Expression |
|---|---|---|---|
| `transient/mesh.rs` | `DEFAULT_MESH_MAX_CELLS_PER_PIPE` | `f64` | `1_000.0` |
| `transient/mesh.rs` | `DEFAULT_MESH_SOUND_SPEED_MARGIN` | `f64` | `0.8` |
| `transient/mesh.rs` | `DEFAULT_MESH_STEP_SHARE` | `f64` | `0.5` |
| `transient/step_control/error.rs` | `FRONT_MIN_CELLS` | `usize` | `21` |
| `transient/step_control/error.rs` | `FRONT_MAX_CELL_SHARE` | `f64` | `0.05` |
| `transient/step_control/error.rs` | `FRONT_UNIFORM_FACTOR` | `f64` | `3.0` |
| `transient/step_control/error.rs` | `FRONT_MIN_CHANGE` | `f64` | `1e-5` |
| `transient/step_control/error.rs` | `FRONT_MAX_EULER_STEPS` | `usize` | `64` |
| `transient/step_control/front.rs` | `EXCURSION_FRACTION` | `f64` | `0.05` |
| `transient/step_control/sizing.rs` | `INVERSE_CFL_MARGIN` | `f64` | `1e-6` |
| `transient/step_control/sizing.rs` | `CALENDAR_ROUNDOFF` | `f64` | `8.0 * f64::EPSILON` |
| `transient/step_control/sizing.rs` | `ERROR_SAFETY` | `f64` | `0.9` |
| `transient/step_control.rs` | `MAX_STATION_REDOS` | `usize` | `2` |

## Composition and coupling

[Transport](../../model/06a-transient-quality-coupling.md) distinguishes
roundoff allowances, a merging distance, a constituent balance test and a
stage prediction proxy. A small proxy need not imply that individual
fractions or temperatures agree. See the [compensated reversal](../../model/coupling94.md).
The optional replay criterion for mole fractions is an absolute engineering
scale independent of the density indicator. The source-basis degeneracy threshold concerns conditioning of mixture
coordinates. Check coincident recipes before fitting a table.

| Module | Name | Type | Expression |
|---|---|---|---|
| `gas/composition.rs` | `MOLE_FRACTION_SUM_TOLERANCE` | `f64` | `1e-12` |
| `quality/delivery.rs` | `HYDROGEN_EQUALITY_MARGIN` | `f64` | `16.0 * f64::EPSILON` |
| `quality/table_basis.rs` | `ROUND_OFF` | `f64` | `MOLE_FRACTION_SUM_TOLERANCE` |
| `quality/table_basis.rs` | `DEGENERACY_TOLERANCE` | `f64` | `1e-10` |
| `quality/transport.rs` | `MERGE_MOLE_FRACTION_TOLERANCE` | `f64` | `1e-12` |
| `quality/transport.rs` | `COMPONENT_BALANCE_TOLERANCE` | `f64` | `1e-10` |
| `transient/study/coupling.rs` | `COUPLING_TOLERANCE` | `f64` | `1e-5` |
| `transient/study/coupling.rs` | `SMALL_CORRECTION` | `f64` | `0.02` |
| `transient/study/coupling.rs` | `MAX_COUPLING_CORRECTIONS` | `usize` | `30` |
| `transient/study/coupling_audit.rs` | `REPLAY_MOLE_FRACTION_TOLERANCE` | `f64` | `1e-5` |

## Correlations, closures and approximation ranges

The transition Reynolds numbers and heat-transfer coefficients come
from the chosen [pipe closures](../../model/02-pipe.md). Test continuity,
slopes and the physical range separately. Drag smoothing regularizes
zero flow. The [hydrogen transition](../../limitations.md) is a blending
convention. Limits on temperature offsets, series expansion and pressure
increments control interpolation and integration. Check against direct
properties when extending the range.

| Module | Name | Type | Expression |
|---|---|---|---|
| `elements/friction.rs` | `LAMINAR_END` | `f64` | `2000.0` |
| `elements/friction.rs` | `TURBULENT_START` | `f64` | `4000.0` |
| `elements/passive.rs` | `RELATIVE_DRAG_SMOOTHING` | `f64` | `1e-10` |
| `elements/pipe/isentropic.rs` | `LOG_PRESSURE_STEP` | `f64` | `0.02` |
| `elements/pipe/isentropic.rs` | `MAX_STEPS` | `f64` | `4096.0` |
| `elements/pipe/relaxation.rs` | `GAS_PRANDTL` | `f64` | `0.8` |
| `elements/pipe/relaxation.rs` | `FREE_CONVECTION_COEFFICIENT` | `f64` | `0.13` |
| `elements/pipe/relaxation.rs` | `CONDUCTION_NUSSELT` | `f64` | `5.783` |
| `elements/pipe/relaxation.rs` | `FORCED_CONVECTION_REYNOLDS` | `f64` | `2000.0` |
| `elements/pipe/relaxation.rs` | `MAX_TEMPERATURE_OFFSET_K` | `f64` | `200.0` |
| `elements/pipe/relaxation.rs` | `TABULATED_OFFSET_LIMIT_K` | `f64` | `LINES as f64 * LINE_SPACING_K` |
| `elements/pipe/relaxation.rs` | `NEAR_LINE_K` | `f64` | `0.2` |
| `elements/pipe/relaxation.rs` | `EXPANSION_RADIUS` | `f64` | `3e-3` |
| `gas/transport.rs` | `HYDROGEN_TRANSITION_FRACTION` | `f64` | `0.01` |

## Physical constants and reference conventions

Keep SI conversions, standard gravity, calorific reference conditions
and gas constants in their defining conventions. In particular the
[calorific calculation](../../model/calorific-iso6976.md) uses its own
reference basis. Changing a published coefficient is a model revision.

| Module | Name | Type | Expression |
|---|---|---|---|
| `elements/pipe.rs` | `STANDARD_GRAVITY_M_S2` | `f64` | `9.80665` |
| `gas/calorific.rs` | `R_J_MOL_K` | `f64` | `8.3144621` |
| `gas/calorific.rs` | `REFERENCE_PA` | `f64` | `101_325.0` |
| `gas/calorific.rs` | `AIR_MOLAR_MASS_G_MOL` | `f64` | `28.96546` |
| `gas/eos/mod.rs` | `UNIVERSAL_GAS_CONSTANT` | `f64` | `8.314_462_618_153_24` |
| `gas/transport.rs` | `BOLTZMANN_J_K` | `f64` | `1.380_649e-23` |
| `gas/transport.rs` | `AVOGADRO_PER_MOL` | `f64` | `6.022_140_76e23` |
| `units.rs` | `PASCALS_PER_BAR` | `f64` | `100_000.0` |
| `units.rs` | `CELSIUS_OFFSET_K` | `f64` | `273.15` |

## Table grids and validation limits

These set resolution, pressure support and admissible errors of
[property tables](../../model/01-gas.md). The validation limits are
comparisons with the property model. They do not measure experimental
uncertainty. Check the edges of the tabulated range and the direct
fallback before changing grid density.

| Module | Name | Type | Expression |
|---|---|---|---|
| `gas/table/local/build.rs` | `GHOST_ORDER` | `usize` | `4` |
| `gas/table/local/validation.rs` | `MAX_RELATIVE_Z_ERROR` | `f64` | `1e-6` |
| `gas/table/local.rs` | `PRESSURE_MIN` | `f64` | `1e5` |
| `gas/table/local.rs` | `PRESSURE_MAX` | `f64` | `25e6` |
| `gas/table/local.rs` | `PRESSURE_CELLS` | `usize` | `120` |
| `gas/table/local.rs` | `CANONICAL_CELLS` | `usize` | `64` |
| `gas/table/local.rs` | `REFINED_CELLS` | `usize` | `96` |
| `gas/table/local.rs` | `PRESSURE_SCALE` | `f64` | `PRESSURE_CELLS as f64 / (PRESSURE_MAX - PRESSURE_MIN)` |
| `gas/table/thermal/validation.rs` | `RELATIVE_Z_LIMIT` | `f64` | `1e-6` |
| `gas/table.rs` | `MAX_DEGREE` | `u8` | `16` |
| `gas/thermal_row.rs` | `LINE_SPACING_K` | `f64` | `1.0` |
| `gas/thermal_row.rs` | `LINES` | `usize` | `6` |

## Calibration and probability evaluation

The confidence quantile and decision levels are statistical choices.
The iteration and underflow guards belong to the probability computation.
See [calibration](../../model/09-calibration.md).

| Module | Name | Type | Expression |
|---|---|---|---|
| `calibration/chi_square.rs` | `ITERATIONS` | `usize` | `500` |
| `calibration/chi_square.rs` | `RELATIVE_TOLERANCE` | `f64` | `1e-15` |
| `calibration/chi_square.rs` | `TINY` | `f64` | `1e-300` |
| `calibration.rs` | `COLLINEARITY_CONDITION_INDEX` | `f64` | `30.0` |
| `calibration.rs` | `CHI_SQUARE_REJECTION` | `f64` | `0.01` |
| `calibration.rs` | `CENTRAL_95_NORMAL_QUANTILE` | `f64` | `1.959_963_984_540_054` |

## Representation sizes and resource ceilings

Layout indices, spline support, derivative widths, component counts
and work limits control representation or memory. Preserve ordering, check
capacity before allocation and compare numerical results before and after
a layout change. A resource refusal does not establish physical infeasibility.

| Module | Name | Type | Expression |
|---|---|---|---|
| `assembly/system/station.rs` | `AD_WIDTH` | `usize` | `8` |
| `assembly/system/station.rs` | `PORT_COUNT` | `usize` | `3` |
| `assembly/system.rs` | `DISPLAY_LIMIT` | `usize` | `8` |
| `gas/composition.rs` | `COMPONENT_COUNT` | `usize` | `21` |
| `gas/table/local.rs` | `PRESSURE_CONTROLS` | `usize` | `PRESSURE_CELLS + 3` |
| `gas/table/local.rs` | `SUPPORT` | `usize` | `4` |
| `gas/table/local.rs` | `FIELDS` | `usize` | `8` |
| `gas/table/simplex.rs` | `MAX_TERMS` | `usize` | `(MAX_DEGREE as usize + 1) * (MAX_DEGREE as usize + 2) / 2` |
| `gas/table/simplex.rs` | `HYDRAULIC_FIELDS` | `usize` | `2` |
| `gas/table/simplex.rs` | `CELLS_PER_TILE` | `usize` | `4` |
| `gas/table/simplex.rs` | `TILE_WIDTH` | `usize` | `CELLS_PER_TILE + 3` |
| `gas/table/thermal.rs` | `MAX_TEMPERATURE_NODES` | `usize` | `51` |
| `gas/table/thermal.rs` | `MAX_RESIDENT_BYTES` | `usize` | `2 * 1024 * 1024 * 1024` |
| `gas/table.rs` | `MAX_SOURCES` | `usize` | `3` |
| `gas/table.rs` | `MAX_COEFFICIENTS` | `usize` | `1_000_000` |
| `gas/thermal_row.rs` | `DENSITY_GAP` | `usize` | `0` |
| `gas/thermal_row.rs` | `RHO_T` | `usize` | `1` |
| `gas/thermal_row.rs` | `RHO_TT` | `usize` | `2` |
| `gas/thermal_row.rs` | `KAPPA` | `usize` | `3` |
| `gas/thermal_row.rs` | `KAPPA_T` | `usize` | `4` |
| `gas/thermal_row.rs` | `QUANTITIES` | `usize` | `5` |
| `nova/nlp/sparse.rs` | `TILE` | `usize` | `4` |
| `nova/nlp/sparse.rs` | `WIDTH` | `usize` | `2 * TILE` |
| `real.rs` | `DERIVATIVE_ORDER` | `usize` | `2` |
| `real.rs` | `DERIVATIVE_ORDER` | `usize` | `0` |
| `real.rs` | `DERIVATIVE_ORDER` | `usize` | `1` |
| `steady/newton.rs` | `TANGENT_SLOTS` | `usize` | `2` |
| `thermal/multilayer.rs` | `MAX_CELLS` | `usize` | `512` |
