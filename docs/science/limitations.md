# GazFlow v2 model limitations

Results apply to the network, controls and conditions used for the calculation. The provenance stamp identifies the EOS, model and solver options, network and boundaries. Fields published as solutions pass the solver checks. Comparisons with results from another model or version must account for the underlying assumptions. [Conventions](model/00-conventions.md) · [Validation matrix](validation/README.md)

[Science documentation](README.md) · [Validation matrix](validation/README.md) · [Use case register](../plans/plan-implementation-simone.md#register-of-23-use-cases)

## Resolution and transfer to new networks

A tight discrete mass balance can coexist with an error in the integrated
supply flow. The [reserved tests](validation/holdout69/protocol.md) compare
both against a wave solution. The [five-run comparison](model/refinement68.md)
can flag unstable differences at common instants. It cannot certify peaks
between samples. Its thresholds are absolute and specific to the study.

The [nested replay diagnostic](validation/precision80/README.md) checks
additional dates on a finer grid. It needs complete, strictly nested
histories and continuous commands. Agreement cannot exclude a peak
between two fine dates. A [compact replay](model/memory79.md) discards
intermediate samples after observing them and cannot serve as that history.

The [dispersion calculation](validation/dispersion82/README.md) ranks
freely propagating modes at chosen frequencies. Reflections, load spectra
and accumulated supply error still matter. On the reserved loop, all
15 local signals pass the 5% check, yet the maximum inventory error is
1.009170 g against 1 g. Both front width errors increase relative to
grid E. This screen has no demonstrated accuracy for active stations,
variable wave speeds or adaptive time steps.

The [characteristic network calculation](validation/acoustic99/README.md)
only resolves linear, lossless transients with aligned delays and constant
wave speed. It is not a production substitute for the implicit solver.
[Current-direction verification](model/verify98.md) is expensive and
cannot resolve discretization error. See the [scale comparison](validation/impact98.md)
for the difference between mathematical and operational evidence.

The [trapezoidal stage experiment](validation/waves100/README.md)
keeps the existing inverse Courant check. It cannot establish that an
undamped method is suitable for abrupt controls, friction or changing
wave speed. For [thermal mixtures](model/coupling101.md), mass and energy
closure alone do not tell us how much gas mixed across a front. The
[cell audit](validation/front104/README.md) for ideal gas reveals
local inconsistencies hidden by a pipe average. It cannot infer a
physical mixing rate or guarantee pressure accuracy at a sensor.
[Parcel volume storage](validation/front109/README.md) improves the mean
for ideal segregated parcels under equal compression work per unit mass.
This direct Euler option excludes heat transfer, active equipment and
real gases. The local error can still exceed the mean by orders of magnitude.
For [rapid ramps](validation/waves105/README.md), refining the pipe
mesh at fixed time step can worsen phase error. Interpolated samples
carry reconstruction error even when sampled endpoints are exact.
The [acoustic planner](validation/waves110/README.md) budgets cell-steps,
not elapsed time. Its linear constant-speed assumptions exclude active
switching. Neither reserved graph passes all checks.

The [new density measurements](validation/density108/README.md)
contain an unresolved uncertainty discrepancy. Agreement within their
printed limits does not establish sub-percent accuracy. The
[viscosity comparison](validation/viscosity107/README.md) finds
systematic underprediction for pure hydrogen in the measured range.
The [optional correlation](validation/viscosity111/README.md) applies
only to pure normal hydrogen. The [Princeton comparison](validation/field112/README.md)
retains a roughly 4% discrepancy in steady air pressure gradients at
Reynolds numbers above three million. Input and surface uncertainties remain.
The [data inventory](validation/data106/README.md) identifies which
measurements are missing for a coupled field replay.

The [laboratory detector study](validation/experimental103/README.md)
uses nitrogen in a tube, hypothetical thresholds and a finite time
window. Neither the number of triggers nor the timing errors qualify
a field protection system or an operating gas network.

The [review](validation/review97.md) shows that a reused Newton
factorization can miss a small flow increment after a step change.
In a separate filling problem a closed energy balance coexists with
a pressure rise error of 0.393% on one large step. Neither observation
provides a general bound on network errors.

The [guarded Newton correction](model/scaling87.md) meets all 144
similarity and representation checks in the generated cases. The
[reduced pressure system](validation/generated78/schur87.md) confirms the
discrete trajectories. All three methods still miss the continuous
reference on 367 of 534 signals. The condition bound applies only to
the reduced linear system at the given Courant number. It is not a
guarantee for the full Newton matrix.

A constant command inside a linear interval can move by one binary64
spacing in the [matched-path study](validation/holdout97/README.md).
The [exact interpolation candidate](validation/holdout97/constant-boundaries.md)
passes two additional passive networks but stalls on an active station
startup. The original interpolation remains in use.

On [generated acoustic networks](validation/generated78/README.md), the
same representation checks can pass while geometric similarity fails.
[Tightening Newton](validation/generated78/tolerance.md) helps available
comparisons but interrupts 24 of 168 runs and leaves the same number of
analytical signal failures on the common subset. Always report missing
comparisons separately.

[Local refinement](../architecture/refinement71.md) is optional. A step ceiling
can conflict with the mesh-dependent lower bound. Composition refinement ranks
pipes in the initial steady state. A later reversal can redirect a front
outside that selection. Repeat with finer global classes before relying on
a local result.

## Scope of work packages 61 to 66

The [matrix](validation/README.md#work-packages-61-to-66) distinguishes analytical validation, agreement between
discretizations, identical replay and laboratory data. On GasLib-4197,
the eight probes do not cover extrema between steps. Common readings can be
up to an hour apart. Runs sharing a starting state do not assess error in
the first 300 seconds. Their 500 m check covers only those five minutes.
Pressure retained in a zone with no storage is an initial condition that
must be documented. An admissible pressure common to all five grids allows
comparison of the calculations without determining the actual field pressure.

Automatic pipe selection and final pressure adjustment were verified
separately. Restarting the controller on 1590 retains uniform bins, one
adjustable control and a 75 s search grid. Restart conditions and timing
evidence are specific to this benchmark. The new validation runner commands
are not HTTP API parameters. These results do not demonstrate industrial
equivalence with SIMONE.

## Scope of the 27 December calculations

On [GasLib-4197](validation/transient/c05/stock58/README.md), the four final setpoints were tuned separately on the days
used to evaluate them. Run times under five minutes apply to replay with a
maximum step of 300 s on the workstation tested. The results cannot guarantee
timing on another machine, inventory recovery with another step size or
availability of additional pressure at a real source. With [fixed controls](validation/transient/c05/convergence58/README.md),
both pressure criteria pass for all four series. For 1590 with relaxation,
the maximum discrepancy falls only from 21.841 to 20.731 Pa over the last
two comparisons. The order of convergence and pressures between observations
remain to be established.

In the [new 1590 series](validation/transient/c05/fenetre59/README.md), changing the width of composition bins affects some
pressures more than halving the time step. At a width of 0.001, the maximum
difference between 75 and 37.5 s is 3.561 Pa, but changing only the width
from 0.001 to 0.0001 at 75 s gives 10.656 Pa. Validation must therefore cover
both settings. Parcel costs and capacity limits remain specific to the cases
studied. Results predating the [molar mass correction](model/sensibilite59.md) retain the engine
version used to compute them. [Refining 120 pipes](validation/transient/c05/pilotage60/README.md) reduces the maximum
discrepancy relative to fine bins to 1.940 Pa on both grids. The selected
sector depends on initial flows and previously studied outputs. There is
no guaranteed error bound for other schedules.

On [C4](validation/transient/b13/README.md#switching-replay-on-27-december-2026), staying within the budget of four rejections does not guarantee
switch timing. The observation interval reaches 150 s and the observed delay
reaches 60.84 s. Comparisons restricted to adaptive times can hide a peak.

[Multisource tuning](model/pilotage59.md) is a local search. Success depends on the declared
capacities and the forecast. The `stock` mode also requires replay at finer
steps. Checks cover accepted steps and cannot rule out an excursion between
steps. [Automatic inventory recovery on GasLib-4197](validation/transient/c05/pilotage60/README.md) covers 1590 with
relaxation and assumes that the last setpoint can be raised by 1,027.876 Pa.
It uses the controller's external replay adapter. This test excludes loading
the full benchmark with its specific initialization into the `stock` command.

[Multilayer soil](model/radial58.md) is coupled to transport in the Rust core. The Leeds
measurements come from a water test rig. Network balances and the closed-pipe
comparison cannot replace gas pipeline thermal data. [Second-order accuracy](model/radial59.md)
is measured under fixed forcing. [Starts under flowing conditions](model/demarrage59.md) pass
after remeshing, with a high cost for abrupt startup. Failures at 100 and
10 m remain reproducible. [Streaming monitoring and damping](model/demarrage60.md) reduce the
cost over 20 s on an identical mesh. Gains on coarser meshes remain
unproven. Streaming monitoring does not bound memory use for parcels or
the event log.

[Automatic Newton selection](model/newton60.md) is the default for new transient calculations.
Prediction is limited to certain hydraulic studies with fixed gas and an
isothermal table. The 4197 benchmark with gas transport retains the reference
path.

## Coverage of the 26 December tests

The [study schedule](model/ruptures57.md) handles a setpoint change at time zero. The TR-BDF2
primitive used alone takes the supplied state. Recomputing a study whose
first profile overrides the base setpoint may therefore change its fingerprint.
The embedded option can now [check a rejected step after restart](model/07-numerics.md#on-board-estimator-option-error_estimator-embedded) using two
half-steps. This changes the trajectory or cost of a study that previously
stopped. On C4, two combinations then exceeded the [four-rejection budget](validation/transient/b13/README.md#switching-checks-on-26-december-2026).
In an isolated sector, uncertainty in closure time can affect pressures until
the end of the day. On [GasLib-4197](validation/transient/c05/relaxation57/README.md), all sixteen days with the corrected
engine meet the 10⁻⁷ kg balance criterion. With unchanged controls, none
restores inventory to within 1 kg. The maximum over all nodes decreases
strictly in only one of the four series. Hourly pressures cannot bound peaks
between observations.

[Multilayer soil](model/radial57.md) and [local refinement](model/adaptation57.md) were available in the Rust
library. The former was then tested in isolation. The latter recomputes
each steady-state start without transferring batch history between grids.
The Leeds benchmark provides no validation on an instrumented gas pipeline.
[Pressure margins](validation/planning/fiabilite57/README.md) measure sensitivity to the scenarios tested. Extrema can
occur between steps. [Newton timings](model/newton57.md) establish no operational time guarantee.

## What does identical replay prove?

Steady-state agreement checks neither the transient storage law nor
composition coupling. For [earlier study files](../contracts/study-v1/README.md#reading-earlier-versions), an omitted option may
select a different method from the current default.

The [4,197-node comparison](validation/transient/c05/stabilite46/README.md) covers fields exported at 325 step ends with
the same controls, conditions and modified limits. Identical outputs apart
from timing and memory measure neither error relative to a real pipe nor
extrema between steps. The original 38 pressure caps and minimum flow remain
incompatible with this scenario. A satisfactory mass balance therefore
cannot establish that this way of operating the network is admissible.

## Scope of public comparisons

On the [triangle](validation/transient/osiadacz_triangle/simone.md), curves are digitized and gas parameters are only
partially known. For [TransHyDE](validation/transhyde/README.md), pressure is estimated for each selected
pipe with prescribed flow and calibrated resistance. The inventory comparison
reuses a reference scenario and both terminal states. The assumption of
constant volume between 2030 and 2045 fails on one pipe. No test validates
autonomous prediction for the entire network. [Nitrogen expansion laws](validation/transient/e06/detente/gaz_reel.md)
are evaluated separately. At [eleven other sensors](validation/transient/e06/detente/trajet/README.md), the calculation
predicts four drops absent from the measurement window. In the same test,
the [ideal-gas reference with friction](validation/transient/e06/detente/paroi/README.md) improves timing for large drops
and worsens it for small ones. On the [real-gas benchmark](validation/transient/e06/detente/paroi_reelle/README.md), friction
improves mean timing for HEOS, but the predicted 15 bar drop at PT213 is
absent from observations at 5.13 MPa. With [heat transfer and a steel wall](validation/transient/e06/detente/thermique40/README.md),
this false crossing disappears in the same test. The 42 delays have a mean
absolute error of 0.352 ms. This comparison on a tube before reflection
validates neither the [ideal-gas bifurcation](validation/transient/e06/rupture40/README.md) nor the opening of a real
pipe. Sonic flow remains outside the network engine's scope.

[Refining GERG inversion](validation/cases/gerg-nist-grid/README.md) reduces mean errors on the test grid, with three
slope reversals remaining among 200 differences between numerical neighbors.
Field measurement accuracy cannot be inferred from this comparison. On the
[582 network with compression](validation/nominations/c12-day582/README.md), both balances pass after correction. The
controls and the reference source contribution remain those of the study.

See the [scientific and industrial benchmarks](validation/benchmarks/reperes-publics.md). The [GasTranSim comparison](validation/transient/yamal/README.md)
covers an ideal pipe with a known initial state. The [582-node network](validation/benchmarks/temoin-582/README.md)
uses synthetic controls and generic stations. [Hourly output on 135 nodes](validation/transient/b13/README.md)
cannot bound a peak between two outputs. None of these three experiments
qualifies an operational network or establishes speed relative to SIMONE.

At the [10% peak](validation/transient/b13/pointes/raffinement.md), reducing the time step alone cannot stabilize inventory
across two meshes. The largest hourly difference between maximum cell
lengths of 2 km and 1 km remains close to 17.52 kg at 75 and 37.5 s. The
10 kg time refinement threshold applies on an identical mesh. Satisfactory
mass balance in each run cannot guarantee inventory accuracy.

On the [4,224-node benchmark](validation/transient/replication/README.md), all 48 cases meet the thresholds after
very-high-precision correction. The six earlier rejections are documented.
The benchmark's 2,112 independent pairs differ from the [GasLib-4197 network](validation/transient/c05/README.md),
where pressure violations persist after 24 h.

## Physical scope

The [wet methane check](validation/hydrates-e08/rosee42/README.md) shows that substituting the prototype dew point
for the supplied dew point can reverse the condensation diagnosis. In the
[nitrogen expansion tests](validation/transient/e06/detente/experience42/README.md), the wall model that improves pressure crossing
times leaves a mean gas temperature discrepancy of 14 K with a probe assumed
to respond instantaneously. Retain the current scope and rejection criteria.

The [vessel calculation](model/blowdown-e06.md) is a standalone study. All three thermal assumptions
require a uniform vessel temperature. Effective area is an input. The [air tests](validation/transient/e06/cuve/README.md) validate neither pipe rupture nor phase changes. Nozzle flow can be
sonic without extending the network model's scope.

The [finite heat transfer model](validation/transient/e06/cuve/echange53/README.md) imposes constant conductance and keeps
the wall at the initial gas temperature. It ignores wall inertia and gas
stratification. No conductance value is inferred from the tests. A pressure
crossing can occur later than in both reference cases.

The [Vessel blowdown panel](validation/transient/e06/cuve/etude/README.md) assumes instantaneous opening, constant
backpressure and an ideal gas with fixed properties. A timing difference
between the two assumptions cannot bound error in a real installation. The
[air reflection tests](validation/transient/e06/retours47/README.md) show persistent period and phase discrepancies. For
the [vessel connected to a pipe](validation/transient/regulation47/README.md), the first check without delay ends at
16 s. The [24 s check](validation/transient/regulation49/README.md) shows that some cases still receiving service at
16 s subsequently reach minimum inventory. Measurement and control delays
have distinct effects.

The [straight-tube nitrogen benchmark](validation/transient/e06/tube49/README.md) allows an instantaneous full-bore
break in a single ideal tube. The calculation tracks the reflected front
until its first return to the break. This command excludes branches,
progressive opening, friction and wall heat transfer. [Comparison with 16 pressure readings](validation/transient/e06/tube49/mesures/README.md) leaves a maximum discrepancy of 15.43 bar. This
separate scope leaves all network engine rejections unchanged. The [steel wall test](validation/transient/e06/tube49/paroi/README.md) reduces mean error at points after reflection. Its +0.42 bar
bias on those 189 points and overrepresentation of the closed-end sensor
prevent generalization. The browser reads four benchmark series when the
inputs match this test exactly.

The [exercise plot](validation/transient/e06/README.md#scientific-scope) marks a geometric cross section on the revision
selected in the form. It creates no accident simulation. Relative diameter
represents neither a flow fraction nor a valve opening coefficient.

[Handling conflicting sensors](model/d02-fenetre-conflit.md) is an option for the pipe estimator. It
does not affect previously scored public data or estimation on meshed networks.

- **Closure on an isolated pipe** uses [characteristic finite volumes](model/02-pipe.md#characteristic-finite-volumes-on-an-isolated-pipe).
  Assumptions include an isothermal ideal gas, zero initial flow, uniform
  horizontal geometry, a single closure without reopening and an impermeable
  downstream wall. The threshold is monitored at computed times. An excursion
  between two times may go unnoticed. Action follows measurement. The export
  covers this standalone calculation. The TR-BDF2 network still fails the
  accuracy check on the first grid of reference case R03.

- The [reinforcement comparison](validation/nominations/c08/README.md) covers passive networks with one inlet and one outlet over separate steady-state horizons. The capacity cut gives an upper bound. A verified point gives a lower bound. Solver failure does not prove that demand cannot be served.
- The [ideal reservoir](model/11-reservoir.md) is an independent study. Pressure depends on inventory at fixed temperature and volume. The calculation passes no constraints to the network solver.
- The **Reservoir autonomy** panel covers the first contact with a limit within the specified horizon. Reaching capacity can precede a shortfall. The displayed interval reflects output resolution. The local study file allows the same standalone calculation to be rerun with its parameters. [Benchmark criteria and limitations](validation/transient/b07-reservoir.md)

- Pipes represent one-dimensional, single-phase gas flow in the subsonic regime targeted by the tests. The one-dimensional Euler equations represent inertia and pressure propagation. Qualification covers intact pipes and the available equipment laws. Ruptures, compressible shocks and phase changes fall outside this scope. [Laws and mesh](model/02-pipe.md)
- By default (`pipe_storage: thermal_relaxation`), the gas temperature offset follows the isentrope and relaxes toward a wall held at the reference temperature. The exchange time is calculated from Chilton-Colburn forced convection, McAdams free convection and conduction. Sound speed is adiabatic for rapid operations and isothermal for slow changes. For GERG methane at 288.15 K, adiabatic sound speed exceeds isothermal sound speed by 20% at 40 bar, 26% at 70 bar and 32% at 100 bar. For abrupt closure at 70 bar, the jump agrees with ρc_sΔv to within 0.1%, and a ramp lasting several hours stays within 0.03% of the isothermal result. Outside the radial model in coupled thermal calculations, steel wall heat capacity is omitted. On time scales between a minute and an hour, real gas retains roughly a third of its offset, which the model erases. Heat transfer correlations carry roughly ±30% uncertainty (published sensitivity), and offset advection is neglected. The free convection correlation for stationary gas (McAdams) is known only to within a factor of two. Over a day on a large network, the residual temperature offset it governs shifts end-of-day linepack by 1.2 t out of 33,400 t relative to isothermal storage. Sensitivity of this figure to the correlation has not been measured. With thermal coupling, the hydraulic stage follows the same relaxation from batch temperatures using the study's thermal exchange model, either an overall coefficient `U` to the soil (`τ = ρc_pD/(4U)`, adiabatic for `U = 0`) or a radial film to the wall. With an overall coefficient, gas retains compression heat for hours (`τ ≈ 2,6 h` for DN500 at 70 bar and `U ≈ 2 W/(m²·K)`), without wall heat capacity. Requesting `pipe_storage: isothermal` with `thermal` retains the former behavior with a one-step lag. Transient results published before this change used isothermal storage, as did thermal studies published before 25 December 2026. Reports C03, C04, couplage56, B02, B03, B04, matin55 and estime56 were recomputed on 25 December 2026. The others carry a dated note ([report status](validation/README.md#choosing-a-check)). An older study file whose request omits the law is replayed with isothermal storage as indicated by its provenance stamp. [Thermal relaxation storage](model/02-pipe.md#thermal-relaxation-storage) · [Coupled thermal model](model/02-pipe.md#coupled-thermal-analysis)
- The inverse CFL floor determines the default transient mesh, with no spatial accuracy criterion. Cell lengths are 45.6 km for Euler and 13.4 km for TR-BDF2 with default settings and a sound speed of 380 m/s before margin. With default relaxation, the selected sound speed is adiabatic and cells lengthen by the ratio `c_s/c_T`. Set `max_cell_length_m` to track a front. Cell inventory uses trapezoidal integration of density. This underestimates steady-profile inventory by 0.2% for a cell from 70 to 60 bar and by 0.9% from 70 to 50 bar.
- Radial soil memory uses a single annular heat capacity. Compared with finely resolved radial diffusion, soil heat flux after a step is 0.19 times the reference at 1 h, 0.71 at 1 day, 1.22 at 7 days and 1.31 at 30 days.
- Under fixed-control N-1 analysis, machine failure shuts down its station without bypass, and station failure removes its bypass too. An isolated outlet verdict can therefore arise from this convention alone.
- The thermal formulation assumes low Mach numbers, with an overall heat transfer coefficient or [radial wall and soil memory](model/05b-transient-thermal-coupling.md#wall-ground-and-optional-conditioning) on configured pipes. It covers enthalpy transport, transient pressure work and isenthalpic expansion in relevant devices. [Simultaneous gas-wall contacts](validation/transient/paroi53/README.md) maintain a common temperature per batch and freeze cₚ during each exchange. The calculation requests a shorter step if 1,024 subdivisions are insufficient. The homogeneous two-capacity annulus retains a prescribed far field. Hydrates and axial conduction are outside the model. Gas quality assumes perfect nodal mixing and neglects axial diffusion. [Optional batch reduction](validation/transient/c02-quality-memory/README.md) conserves integrated quantities but can smooth fronts within bins. A capacity limit can interrupt the calculation. Transient boundaries prescribe pressure or mass flow. [Thermal model](model/05-thermal.md) · [Quality and energy](model/06-quality-energy.md)
- [Delivery tracking](validation/transient/c04-delivery/README.md) assigns initial inventory a distinct origin. Mixing is instantaneous at nodes. The resolution of exceedance durations is limited by transport subintervals and batch resolution. Volumes, gross calorific values and Wobbe indices depend on the declared reference conditions. No metering certification has been performed.
- For gas properties, GERG reference cases cover a documented range of temperatures, pressures and compositions. Tables use declared source mixtures with rules for extending physical axes and rejecting compositions outside the simplex. Volumetric calorific values depend on explicit ISO 6976 reference conditions and the method's scope. [Properties and interpolation](model/01-gas.md) · [ISO 6976](model/calorific-iso6976.md)
- For viscosity, Lee-Gonzalez-Eakin (without H₂) and Lennard-Jones (with H₂) differ by −6.2% for methane at 70 bar and 288.15 K and by −7.5% at 1 bar. Between 0 and 1% H₂, linear weighting ensures continuity. This numerical convention has no supporting measurements in that range. The Lennard-Jones law is validated only between 10.7 and 247.5 bar (15 points). Its dilute term includes the factor 0.95 attributed to equation 27 of Owuna et al. (2025). Access was denied, so the text could not be rechecked and the code was left unchanged. This term dominates at low pressure. The law gives 8.39 µPa·s for pure H₂ at 298.15 K and 1 bar (8.83 without the factor, +5.3%) and 10.17 µPa·s for methane at 288.15 K and 1 bar, 7.5% below LGE (10.99). A bias of around −5% is therefore possible in low-pressure distribution outside the measured range. Parameters for He, O₂, CO, H₂O, H₂S (Svehla, 1962) and n-C₇ through n-C₁₀ (Chung et al. correlations, 1988) are used only for trace components and lack mixture measurement validation. [Viscosity](model/01-gas.md#transport-and-thermal-baselines)
- GERG-2008 rejects a root denser than Kay's pseudocritical point below its temperature (`LiquidLikeRoot`). This guard does not compute a phase envelope. Above the pseudocritical temperature, a two-phase or retrograde state of a rich gas may still be reported as homogeneous. The extended range (60–700 K, ≤ 70 MPa, outside 90–450 K and ≤ 35 MPa) is accepted. `Gerg2008::range` identifies it but is not yet connected to warning assembly, so detailed results carry no warning. [GERG](model/01-gas.md#composition-and-eos-selection)
- Papay and linear AGA enforce no bounds. Steinbach (2015) specifies them for natural gas up to 150 and 70 bar respectively (`PseudoCriticalForm::max_pressure_pa`), without a reduced temperature bound. For pure H₂ at 70 bar and 283.15 K, Papay gives Z = 1.000001 versus 1.0430 for GERG, overestimating density and linepack by about 4% without a warning in the result. [Reduced correlations](model/01-gas.md#composition-and-eos-selection)
- Machine discharge temperature follows the first law using EOS enthalpy (h₂ = h₁ + H/η). Head retains the closed-form isentropic expression with suction κ, differing by −0.07 to −0.19% from exact GERG head between 30 and 85 bar. This gives a 0.005 to 0.08 K discrepancy in T₂. Dynamic terminal loss at the discharge port is evaluated at suction temperature and underestimated by about 10% at 50 → 70 bar. Fixed losses are unaffected. [Discharge temperature](model/04-stations.md#discharge-temperature)
- The Cv valve follows IEC 60534-2-1 with the real-gas isentropic exponent κ = ρc²/p in place of cp/cv. The IEC range 1.08 < κ < 1.65 is checked. The standard does not address real gases. This choice follows ISO 5167-1 and ISO 9300. [Cv valve](model/03-cv.md)
- [Free and generic stations](model/04-station-control.md#modeling-levels) provide preliminary power estimates. They model neither fuel nor drive costs. NoVa verification requires detailed controls for compression.
- Machines use maps and laws supplied for steady conditions. Surge and choke bound the operating range. The model excludes mechanical startup, controller response and recycle transients. In steady and transient calculations, a station controlled by suction pressure, flow or speed closes at zero flow when discharge pressure would fall below suction pressure. In transients, the decision occurs outside Newton between trials. Timing is known to within one step, with at most two active-set changes per step. If closure isolates a zone with demand, diagnostics identify the zone that lost its pressure reference. Open questions about GasLib-582 catalog conventions include reduced operation of the reciprocating compressor and its listed maximum torque of zero, as well as the mixed configuration of station 5 (a reciprocating compressor and a turbocompressor on two shafts in the same stage). Its load split retains one degree of freedom that only a prescribed speed on one shaft removes. [Station controls](model/04-station-control.md) · [GasLib reciprocating compressor](model/piston-gaslib.md)

## Reflections in branched networks

In the [pneumatic tests](validation/transient/e06/ondes45/README.md), the frictionless isothermal calculation poorly
reproduces oscillation decay after several returns. Small pressure differences
around ambient pressure, equal diameters and closed ends do not reproduce
discharge from both sides of a rupture. Rejection remains necessary.

The [twenty-branch air benchmark](validation/transient/e06/branches50/README.md) compares crossing times for a single
threshold on the published plots. Opening times and complete histories at
tees are missing. Wall sensitivity cannot identify a heat transfer
coefficient. The [second contraction coefficient](validation/transient/e06/branches51/README.md) reverses the sign of
the error at small openings without explaining the incident front. With
[flow-dependent convection](validation/transient/e06/branches53/README.md) and a wall fixed at 288 K, all 24 crossings
arrive too late. Eight grid discrepancies also exceed the 0.05 s criterion.

The [CH₄ and CO₂ test](validation/hydrates-e08/melanges50/README.md) covers dissociation equilibrium with comparison to
pure-gas pressures. It validates neither a formation law nor pipeline kinetics.

## Solving for an operating state does not establish service feasibility

For the [three 4197 nominations](validation/transient/c05/nomination50/README.md), all 39 changes to bounds remain in force.
Hourly pressures and step ends cannot bracket all extrema between steps.
The [single-inlet mixing calculation](validation/transient/c05/melange50/README.md) applies at steady state to a loop
without internal supply. Flow smaller than the precision of the overall
balance may suffice to determine a mathematical solution. The physical
composition of a stagnant volume remains unknown.

## Interpreting monitoring records

The [saved pressure summary](../testing/transient83.md) compares a
reported extremum with recorded pressures at the same node. A missing
peak in the plotted curve can reflect output thinning. Even a complete
sequence of accepted endpoints cannot rule out a peak inside a step.
After a stream interruption, verify the archived status before interpreting
the apparent end of the run.

On [GasLib-582](validation/planning/replan49/README.md), the improvement in midnight inventory using two pressures
and one flow includes a rounding change. The [integrated replay](validation/planning/replan50/README.md) also
checks the effect of time step size on the simulated outcome. Forecast
and reference share the physical model. Cumulative demand is identical
for the continuous profiles. Numerical integrals of additional demand
differ by 2.26 kg between the two grids used for the outcomes. Shifting
the peak within the day is enough to trigger mode changes absent from
the forecast. The grid differs. The former internal balance for the hold
strategy exceeded the threshold. The [new balance](validation/planning/bilan52/README.md) narrowly passes with
the same states. The grid discrepancy persists. Two schedules cannot
establish either optimality or network observability.

The [GFS2 backup](../testing/reprise49/README.md) ends at the copy marker. [Recovery of subsequent events](../testing/reprise50/README.md)
depends on the fragment transferred before failure, its end marker and
the complete request. [Interrupting the process](../testing/reprise50/interruption.md) before the marker requires
access to the primary again. The test does not measure what an isolated
site would lose during transfer. Multisite replication and third-party
delivery remain untested.

The [simulated handover](../testing/surveillance42/README.md) relies on bounded synthetic measurements and
the local log for both roles. The view checks the consistency of the JSON
result without authenticating its fingerprints. The displayed time is
scenario time. An alert denotes a balance discrepancy over one minute,
and several minutes may describe the same event. A bias that also affects
the control volume can mimic a loss. An incident during a measurement gap
may go unnoticed. No equipment is controlled.

An [independent cumulative register](../testing/surveillance45/README.md) can reveal inconsistent measurements.
Declaring this check makes it mandatory at the point concerned. In tests
targeting its failures, all twelve simulated losses go undetected. A register
derived from the same signal as flow offers no protection against shared
bias.

[Balance availability](../testing/surveillance46/README.md) is assessed from closing readings received after
initialization. A single interruption may affect both sections. Its count
measures neither leak duration nor real-time availability of the transmission
system.

The [secondary signal](../testing/surveillance47/README.md) describes a discrepancy between local flows and
changes in inventory. Shared bias can also produce this signal without any
loss. It neither restores the primary balance nor allows a leak to be
located. No discrepancy in 910 loss-free section-minutes does not prove a
zero rate. The rule of three bounds the rate at 0.33% per section-minute
at 95% confidence under an independence assumption violated by persistence.
A minute whose balance shows an unexplained mass gain above the guard
threshold is never classified as healthy. [Adjusted forecasts](../testing/prevoir47.md) use simulated
delays and final data. Results during outages cannot establish a general
choice of method.

The [acoustic calculation with radial diffusion](validation/transient/e06/ondes46/README.md) covers small disturbances
in rigid tubes of initially stationary air. Opening conditions and sensor
response remain uncertain. Network ruptures remain excluded.

## Computation, data and results

On the [controlled day with 4,197 nodes](validation/transient/c05/pilotage42/README.md), all 325 step-end checks pass
under the study limits. The original 38 caps and one flow bound remain
incompatible. The final internal balance meets the C05 threshold. The
[published inventory check](validation/transient/c05/pilotage42/README.md#inventory-published) exceeded 10⁻⁷ kg at 77 step ends before the
summation fix. With compensated summation, the absolute maximum over all
325 step ends is 8.50 × 10⁻⁸ kg. A shooting calculation over the last hour
does not exactly predict the inventory difference in continuous replay.
The time steps differ.

- The [24 h table](../quickstart.md#check-the-next-days-linepack) compares all completed intervals, seven per page. The reading tolerance in kg applies to mass at each deadline relative to opening mass. It guarantees no bound between deadlines. The table excludes future deadlines, reconstructs no missing output and makes no clock-change adjustments. The pressure difference uses the same published identifiers at both times. Restored inventory proves neither a return to the initial state nor future delivery capacity. [Seven-day control](validation/transient/b13/pointes/campagne/stock/pilotage/README.md) remains isothermal with constant composition and no active compression.
- The [experimental detector using independent inventories](../testing/r14-inventaires.md) assumes measurements independent of the unavailable forecast. On the benchmark, it misses three losses and produces one false alarm. It is unqualified for operational monitoring.

- The [isothermal GERG table](validation/transient/b13/pointes/campagne/cli.md) is a fixed-composition approximation. Outside 1 to 250 bar absolute, the core extends the curve along its tangent. The UI warning relies on available extrema. It does not cover every internal solver evaluation. Retain the direct formulation as a check when the discrepancy could change the decision.

- The [pressure report](model/07-numerics.md#pressure-and-linepack-at-end-of-time-step) covers only declared nodal bounds and accepted step ends. It can miss excursions during a step, inside a pipe or before the first step. For interrupted runs, distinguish observation coverage from simulated duration. Reducing output hides detail. Reopening a local result cannot reconstruct it.

- The guided transient form exposes a global maximum cell length. On a single-pipe network, the selected number of cells is converted to meters. With a step bound or prescribed step, the engine still manages step ends associated with setpoints and requested times. The archived result gives actual coverage. Advanced parameters absent from the form remain in the model JSON. [Settings and units](../testing/transient-timeline-b09.md#configure-the-model-without-json)

- The [GasLib-40 report over 49 h](validation/planning/plan49.md#re-read-the-report-in-gazflow) covers two controls for station 4 at identical demand on the isothermal benchmark. The panel checks the fingerprint of received bytes and consistency of the reader's report. Original logs remain necessary to check masses at each customer and accepted steps. The report gives mass delivered, inventories and fuel estimates. Cost remains unavailable because purchase prices and the origin of the fixed-pressure supply are missing. Issuer identity and engineering decisions follow separate procedures.

- In pressure comparisons, the maximum covers common published times for the selected node. If several times yield the same absolute discrepancy, the report retains the first. Gaps remain unfilled, without interpolation.

- The minimum outlet margin in a steady-state study or hydraulic replay is the smallest signed difference between computed pressure and a specified bound at an outlet node. For a lower bound it is pressure minus the minimum. For an upper bound it is the maximum minus pressure. The summary reports the number of outlets covered and requires an identical revision. A positive partial margin establishes neither full outlet validation nor compliance with contractual nomination thresholds, and conveys no approval.
- In the capacity form, the factor multiplies the bounds on nominal withdrawal. A factor of 1 represents nominal conditions. Each verified fraction relies on a trial and a hydraulic replay. An interrupted search, unresolved trials or nonmonotonic feasibility cannot yield a guaranteed maximum.
- A transient map shows the last published output. Intermediate times and extrema between outputs cannot be inferred. A planning study and an archived calculation have distinct identifiers.
- Navigation between pages carries over a network identifier. In particular, **Simulate a day** transfers neither the nomination control nor its verdict. A new screen may read a newer revision of the same network. Check setpoints, study file and version before proceeding. The simplified home screen diagram is limited to 50 nodes and 100 components. It shows connectivity only, with no representation of flows or physical distances.

- In [protected mode](../testing/access-and-restore-d06.md), approval applies to an archived version and retains the numerical status and study limitations. Browser batch mode waits for the full result and depends on proxy timeouts. Only a client capable of supplying the authorization header can follow the protected WebSocket stream directly.

- The B14 and B14-BIS variants on GasLib-11, 40 and 135 use synthetic withdrawals and controls. Each variant starts from its own initial state. Only recognized bytes for each of the two campaigns are accepted. This check qualifies neither the data nor the results. The outage applies from the start, with no failure event during the day. A variable B14-BIS support pressure follows hourly setpoints from the file using linear interpolation. The calculation takes these values as prescribed conditions. Station setpoints and observed modes undergo separate checks. The UI shows published data, including initial inventory when present in the summary. Completed runs expose the initial equilibrium check, which may be missing after interruption and in older archives. All nine cases from the first campaign remain rejected. For each campaign, the benchmark report includes the study verdict and internal bound checks. F1 timing thresholds are acceptance targets. [B14 guide](../testing/etude-b14.md) · [F1 protocol](../testing/temps-etude-f1.md)
- After opening an archived result or replaying a ZIP, the B14 variant is identified from a recognized campaign file and a unique match to the study's effective inputs. The comparison also covers setpoints, model and output grid. It is restricted to the Editing and Administration roles. The replay address restores the archived result on the same server. After reloading, repeat the match with the campaign file. The physical verdict depends on the calculation results and benchmark report. An older study file whose explicit inputs changed representation may remain unattributed. [B14 replay](../testing/etude-b14.md#compare-archive-and-return-the-dossier)

- In the B14 v1 reference case on GasLib-11, enhanced precision changes the solver's relative tolerance from 1e-8 to 1e-10. This test also uses the original file, other setpoints, model and benchmark thresholds. Convergence, margins, balance and coverage still require review for each variant. [B14 guide](../testing/etude-b14.md)
- B14-SERVICE covers three synthetic GasLib-11 days with the tolerances in the approved file. The hourly CS02 setpoint at peak demand is interpolated between points in the file. Check tracking against the setpoint margin published per machine for accepted steps. An incomplete tracking diagnostic leaves this check indeterminate. Replay identification uses archived inputs, including speeds in revolutions/s. [B14 guide](../testing/etude-b14.md)

- In **CSV tables**, the [minimum values appendix](../architecture/import-tables.md#transferring-reviewed-minimum-pressures) may accompany converted values. Without it, absolute minima remain usable but lose their original interpretation. A fingerprint check proves neither the declarant's identity nor the supplier's convention. Keep GasLib nominations separately.
- CSV round trips preserve machine and drive measurement points. This data transfer check qualifies neither interpolation nor the operating ranges of these machines. Strict GasLib-39 import rejects six ambiguous minima. Review preserves original values and requires a sourced decision for each component before creating a revision. Import after review does not establish nomination feasibility. [GasLib-39 acceptance test](../testing/corpus/README.md#gaslib-39-boundary-zero-diagnosis)

- Unconverged states and interrupted integrations carry explicit statuses. By default, a stopped transient retains all accepted steps. With on-demand output, only requested results at times reached are available. A curve can hide a peak between outputs. The summary for new studies gives global extrema observed across accepted steps and their coverage. It cannot guarantee capture of a maximum between calculation steps. The initial state is counted separately. [Station minima](model/04-station-control.md#observation-of-stations-in-transient-operation) cover constraints evaluated at accepted steps. A stopped or bypassed station may have no evaluated machine constraints. Nodal bounds remain checked only at published states. Nodal margins assume a verified network revision and apply to that network's bounds. The hydraulic ZIP omits additional nomination bounds. Checking them requires the separate reference case from GasLib-11 acceptance testing. Point-by-point comparison requires a common revision and identical published times without interpolation of differences. Study replay uses the destination server's engine. Adding output times imposes extra step ends and may alter the numerical trajectory. For thermal and quality calculations, hydraulic closure uses the field from the last accepted step, reducing nominal coupling order to one. Mesh, step size and boundary conditions affect discretization error. [Numerics and performance](model/07-numerics.md)
- In the [pressure jump study](validation/front90/README.md), a single extra cell can prolong Euler smoothing. The two experimental variants avoid that switch in the tested case but miss the width budget. The optional wave prediction assumes fixed incoming characteristics and cannot predict later reflections from a network.

- The monotonicity floor `Δt_étage > Δx/(2Λ)` suppresses cell-to-cell oscillation behind a front for backward Euler only. TR-BDF2 can overshoot the plateau behind a steep front even above the floor. After instantaneous closure, the characterization test measures overshoot of 14 to 15% of the Joukowsky jump and total variation in `p` of 1.40 to 1.51 times that jump (Courant numbers from 1.8 to 3), versus 1.0000 for Euler. An independent linear replay gave 16 to 21% and 1.46 to 1.78. The wall jump remains exact. After a declared discontinuity, the transient study (`simulate`, API v2) takes progressively larger backward Euler steps while the front is steep (one cell accounts for more than `max(5 %, 3/(N−1))` of the pressure variation, pipes with at least 22 points). Measured overshoot falls from 15 to 20% to less than 2% without extra steps, at the cost of spreading the front over roughly twenty cells ([Restart after a discontinuity](model/07-numerics.md#restart-after-discontinuity)). The initial measurement here applies to the bare integrator. Pipes with fewer than 22 points receive no smoothing. [TR-BDF2](model/07-numerics.md#tr-bdf2-and-continuity-diagnosis)
- The API uses the convective term for steady-state calculations and transient initialization if `convective_term = true`. Cells explicitly treated as quasi-steady in the core retain their algebraic law without convection. Thermal and gas quality closures retain their qualification scope. [Pipe law](model/02-pipe.md)
- In the absence of `max_cell_length_m`, the [default study mesh](model/07-numerics.md#default-transient-mesh-via-api) uses 80% of minimum sound speed and half the maximum step. The cap of 1,000 cells per pipe can make the step incompatible with the inverse Courant floor. Excessive explicit cell length carries the same risk. Without a limit, the core primitive retains one cell per pipe.
- [Prescribed-step mode](model/07-numerics.md#fixed-step-operation-mode) does not measure temporal error. Outside restarts, backward Euler uses one stage and TR-BDF2 two. The schedule can shorten a step, and Newton failure can trigger a reduction. Check convergence by refinement.
- The isothermal adaptive controller handles explicit slope changes in prescribed pressure by restarting with error-estimated Euler steps. Both C5 and C4 meet the four-rejection budget and plateau values with isothermal storage. With default thermal relaxation, C5 still meets the budget and C4 records eight rejections for the same plateaus. Local control cannot bound cumulative discrepancy relative to a finer mesh. It cannot time a switch more precisely than the calculation interval spanning it. Data from these two benchmarks do not qualify thermal trajectories, gas quality or real station margins. [Step control](model/07-numerics.md#schedule-and-time-step-control)
- In adaptive mode, restart after a discontinuity still depends on step bounds and tolerance. In the C1 ramp reference case at relative tolerance `10⁻⁴`, 500 m and 400 m cells are rejected at startup and 250 m cells after 3,600 s. Runs at 200 m and 125 m reach 14,400 s and verify both plateaus. Rapid operations and fronts in short pipes remain sensitive to mesh and integrator. [C1 and front diagnostics](validation/transient/b14/regularite.md) · [Step control](model/07-numerics.md#schedule-and-time-step-control)
- Conditional events read nodal pressure or flow at a component inlet. They use accepted states and available stages to look for crossings. The `conditional_monitoring` field flags an interval when the minimum step precludes meeting tolerance or confirming an interior observation. The `sampled` status remains limited to observations. An excursion between them may go undetected, and no status certifies continuous compliance with limits. Rearming is evaluated at step ends. An adaptive action changing flow retains the limitations of restart after an operation. [Conditional events](model/07-numerics.md#conditional-events-step-4b)
- Rejecting a configuration for an incompatible zone balance does not rule out other controls. The verifier determines the overall verdict. In the [day with a factor of 2 counterexample](../quickstart.md#interpret-the-verdict), the pre-fuel deficit follows from the negative upper bound on total net injection. The simplified text retains the original rationale in the details.
- Point checks distinguish nomination pressure margins from network pressure margins. The network summary covers only outlets with known bounds and pressure. An absent bound implies neither zero nor infinite margin. A margin in bar cannot be converted directly to deliverable capacity. The CSV includes raw margins and available tolerances in Pa.
- Local execution covers steady state, batch transient and NoVa on the installed catalog outside protected mode. Fingerprints check network data and the referenced nomination. They cannot guarantee identical software versions, libraries or bitwise agreement across platforms. Browser and CLI comparison checks integration of the shared engine. Independent physical validation requires other references.
- NoVa certifies feasibility of a replayed point under declared conditions. Proven infeasibility rests on the supplied structural proof. Interrupted searches, solver failure or lack of a verified point leave the verdict open. Available points or proofs bound capacity. The N-1 catalog depends on the equipment and controls supplied. [Statuses and review](model/08-nova.md)
- The [GasLib-11 search defaults](../architecture/demo72.md) are study assumptions restricted to the original catalogue examples. The GasLib-11 UI demonstrations obtain a verified point for both day and peak with G20 and a withdrawal factor of 1. With the default H gas, the same peak search ends without a verified point. [Calculation assumptions](validation/nominations/README.md#gaslib-11-demonstrations-in-the-interface) differ between the UI and the `nominated_study` research benchmark. The [local engine](../quickstart.md#run-calculations-from-the-command-line) executes the form request on installed data. A diagram of a network without complete coordinates shows connections and cannot be used to measure distances. [Demo workflow](../quickstart.md#4-validate-a-nomination)
- For the published nominations on GasLib-582 (`mild_618`) and GasLib-135, the search ends without a verified point (`not_found`) and no infeasibility is proven. On GasLib-582, all 76 published decision combinations are ruled out with explicit reasons in the log. Discrete decisions are selected by filtered, ordered enumeration. There is no mixed-integer optimization (MILP) stage. [Full nominations](validation/nominations/README.md)
- NoVa excludes isolated components with zero nominations at all boundaries, checks the balance of the others and replays each active zone with a published pressure reference. Direct steady-state calculation requires a reference pressure per component. The study log retains the decisions evaluated and the first diagnostic for each. [Replay principles](model/08-nova.md)
- On failure, the steady-state diagnostic identifies a zone with demand isolated from all pressure references at the last iterate. It describes the calculation state at that time. In NoVa, a flow-based balance filter screens out configurations with impossible balances before solving. This necessary condition cannot prove the feasibility of the remaining configurations. An approximate pressure score then orders budgeted trials. It provides no problem relaxation and eliminates no configurations. Full replay remains the sole feasibility criterion. [582 feasibility study](validation/diagnostics/gaslib582-nomination-feasibility/README.md) · [NoVa algorithm](model/08-nova.md)
- Calibration estimates parameters covered by observations and available sensitivities. Rank and uncertainty indicate identifiability. Numerical rank detects only exact deficiency. Roughness and efficiency fitted to the same pipe remain nearly collinear. Only `λ/η²` is well determined. Calibration issues a warning in this case and when normalized condition number exceeds 30. Intervals are linearized and truncated at declared bounds. The global χ² test flags declared standard deviations incompatible with residuals without rescaling covariance. Check measurements, their standard deviations and parameterization before transfer to another topology or operating range. [Calibration](model/09-calibration.md)
- A closed regulator with a positive pressure margin providing the sole supply to a zone without storage (only short pipes, no ordinary pipes) no longer makes the implicit transient step singular (fixed in December 2026). Without withdrawal, the closed zone retains its start-of-step pressure or the opening pressure of a boundary device if required by that device (zero-volume limit of mass balance). With withdrawal, the step uses pseudo-transient continuation and the regulator reopens. Published equations remain those of the step without fictitious storage. A zero-volume zone retains no mass. Between steps, only this hold rule defines its pressure. [Numerics](model/07-numerics.md#first-transient-euler-step) Fixed GasLib terminal losses (`pressureLossIn/Out`) for an operating regulator are exact without regularization. The step from 0 to 2 kg/s and prescribed differences within 100 Pa of total loss converge. [Elements](model/03-elements.md#regulator-in-service)
- [Replay with modified controls](validation/transient/c05/echelle40/README.md) retains nomination flows at startup. Accepting the computed point requires raising 38 nodal caps and allowing one reverse flow. These adjustments are determined after calculation. Even with these limits, two nodes are below minimum at 4 h 25.
- On the 4,197-node network, a [strict reading of bypasses](../../scripts/r08-4197/nominations.md) rules out all 2,859 nominations for steady-state startup. The mandatory bypass at regulator 110 has no admissible path to supply its sector after mandatory closures. Even granting favorable initial inventory, the [isothermal Papay bound](../../scripts/r08-4197/inventory.md) and cut at 28 together exclude 2,843 cases over 24 h. The remaining sixteen are not declared feasible.
- On GasLib-4197, distinguish the [N12 steady-state variant](../../scripts/r08-4197/transit.md), the initial calculation below and the [C05 transport day](validation/transient/c05/README.md). For `hot_2476`, the [two mandatory bypasses](../../scripts/r08-4197/structural.md) contradict the topology under a strict interpretation of the files. Variants with invented controls leave this contradiction unresolved.

- For GasLib-4197 at steady state, the complete `hot_2476` network can be solved only under study assumptions absent from the published data (`study` in `gazflow-io`, test `steady_gaslib4197_global`). Its 11 sources publish bulk properties without composition. The core transports them as pseudo-constituents (mixing by molar flow, Kay's rule, Papay using the local mixture, withdrawals in normal volume converted with the mixture's normal density). The study assumes invented “all open” controls (open valves, stations bypassed except one shut down because a lossless path already connects its ports, regulators bypassed or fully open without setpoints), reference pressure at the published upper bound of the highest-flow source and gas at the 32 injecting outlets taken from the nearest source by graph distance (`injection_gas`). This is no operating point. The study explicitly shows that 698 of 4,197 pressures exceed their published bounds. Realistic controls (regulator setpoints, station configurations) and validity of gas assigned to injections remain to be established. If the study supplies molar compositions instead, source conversion still uses GasLib `normDensity` and outlet conversion uses EOS density. These bases can diverge. Constant viscosity must be declared. Bulk gas precludes thermal coupling and tables. Strict kg/s import requires declared densities for equipment volume-flow envelopes. [Quality and energy](model/06-quality-energy.md) · [4197 diagnostics](validation/diagnostics/gaslib4197-fixed-loss-branches/README.md)
- In transient GasLib-4197 runs, volumetric setpoints use the local mixture's normal density at step start. Thermal coupling and tables remain rejected for this bulk gas. The [day without reduction](validation/transient/c05/README.md#day-without-reduction-on-december-17-2026) reaches 86,400 s with 24 hourly outputs and 701 nodal pressures out of bounds at the end. The [run with 256 parcels per pipe](validation/transient/c05/README.md#rejection-at-256-parcels-on-december-17-2026) stops after 81,225 s in `pipe_1213`. Full comparison of the two policies remains rejected. Early interrupted runs no longer reflect the duration reached without reduction. [Parcel transport and merging](model/06-quality-energy.md#fusion-of-slices-at-the-inlet)
- A parcel mass discrepancy was observed once on GasLib-4197 at 21,600 s in `pipe_3424` (−9.7·10⁻⁹ kg against a step tolerance of 2.3·10⁻¹⁰ kg). The pipe (513 m, one cell, approximately 9,200 kg) is nearly a dead end. The discrepancy equals 10⁻¹² of its mass and 10⁻⁸ of the mass exchanged during the step. Roundoff tolerance scales with inventory and is independent of exchanged mass. There is no evidence of a transport defect. The discrepancy stems from accumulated roundoff or the cell balance residual. The step is repeated at 150 s with no further effect. The case has not recurred since the bin correction, and tolerance remains unchanged.
- Shorter time steps create more gas parcels. On GasLib-4197, a cap of 256 parcels per pipe suffices at 300 s but interrupts the day at 150 and 75 s. A cap of 1,024 allows completion. The pressure discrepancy between grids, at most 210 Pa, does not decrease for nomination 2476. [Test](validation/transient/c05/pas55/README.md)
- The default [stage coupling](model/06a-transient-quality-coupling.md#predict-composition) has been checked against three [exact solutions](validation/transient/couplage56/README.md) on a single pipe. Its displacement indicator can miss a newly injected gas at a reversal. In a [compensated reversal](model/coupling94.md), the hydrogen mole fraction in the stage differed by 0.00744 and the temperature by 1.79 K despite closed accepted balances. An optional Rust stepper replay detects this defect and can repeat the solve. It checks the mean-flow predictor in pipe cells only. No measurements confirm it on a real network. Variable-composition transient calculations published before 23 December 2026 use the former coupling with a one-step lag. Some have yet to be repeated.
- A section isolated by device closure retains pressure at closure time, known to within one step. Grid differences reach 69 Pa on GasLib-4197. [Test](validation/transient/c05/composition56/README.md)
- An instantaneous flow jump at the initial time creates a first-order injected mass error of 85 kg for a jump from 0 to 2 kg/s with a 120 s step. A ramp avoids it.
- A 24 h day runs on GasLib-582 under a synthetic low-flow scenario (the published `mild_618` nomination has no steady state). It tests numerical stability and mass balance without representing realistic withdrawal. [GasLib-582 day](model/07-numerics.md#full-day-on-gaslib-582-work-package-2c)
- For controlled devices, Newton selects between a regulator or station setpoint and its limits. Solution uniqueness remains unproven in a meshed network with several controlled devices. Recycle is quasi-steady (no anti-surge dynamics). Startup and shutdown follow ramps of declared duration. Unlike a conditional event, a mode switch can be timed only to within one step. [Controlled devices](model/10-organes-pilotes.md)
- On the [installed engine](validation/transient/b13/pointes/campagne/cli.md), the table gives medians below 10 s for the first two ramps at 60 bar absolute. The next two exceed 10 s and all four have a pressure violation. The [53 bar absolute check](validation/transient/b13/pointes/campagne/consigne.md) uses the same prescribed flows with different initial inventories.

- The [24 h benchmark on 135 nodes](validation/benchmarks/d14-full-networks/README.md) still exceeds 2 s with a maximum step of 300 s. Earlier eight-thread measurements and recent two-thread pairs use different protocols. The [hourly test](validation/transient/b13/README.md) on a slow ramp excludes rapid operations. For adaptive TR-BDF2, step doubling remains the default error check and the embedded pair is optional. [Core settings](model/00-conventions.md)
- Each external case has its own scope. Cha09 covers transient pressure and flow profiles. The TRR154 GasLib-11 reference used covers initial hydraulics. The closure and mass basis of the Osiadacz triangle curves still require documentation for a qualifying comparison. Red, partial and pending cases are detailed with their causes. [Transient references](validation/transient/README.md) · [Validation matrix](validation/README.md)
- [D04 cyclic prediction](../testing/anticipation-d04.md) is checked on a periodic isothermal pipe. Estimation intervals cover the initial state. Forecasting remains deterministic, crossings are sampled and cold restart time is counted separately.
- The [multiperiod planning service](validation/planning/c11.md) compares mass purchase options from a supplied state. Tariffs, demand, available choices and operations are study inputs. Replay checks calculated states and retains rejections. Results indicate feasibility of selected plans in the model and expenditure over the period. Evidence is limited to integer enumeration and synthetic hydraulic cases. The [delivery check](validation/planning/c11-service.md) accepts flow through a station bypass only with a verified history. TR-BDF2 mass comparison remains unavailable at an outlet with unknown initial flow.
- Two daily schedules lead to different midnight states. With thermal relaxation storage, gas has yet to return fully to wall temperature. On [GasLib-582 at 6 h](validation/planning/matin55/README.md), inventory remains 2 to 3 kg below nominal and differs by 0.8 kg between sequences. Inventory adjusted to reference temperature is compared with nominal using a tolerance derived from Newton resolution (a loose bound dominated by steady state). Between sequences, inventory differences are valued at the gas price. A ranking is declared only if this amount remains below the smallest cost margin. On this benchmark, regret cannot be calculated for a choice rejected in the realized scenario. If the closing state leaves the ranking undecidable, a zero cost difference does not confirm the choice. The [decision38](validation/planning/decision38/README.md), [actif40](validation/planning/actif40/README.md), [replan42](validation/planning/replan42/README.md), [replan49](validation/planning/replan49/README.md), [replan50](validation/planning/replan50/README.md), [regimes54](validation/planning/regimes54/README.md), [report55](validation/planning/report55/README.md) and [c12-day582](validation/nominations/c12-day582/README.md) reports still require equal closing inventories (`check_stock` at a relative tolerance of 10⁻⁸ or a final difference of 1 kg) with isothermal storage. When recomputed with relaxation, they will need to adopt the same criterion.
- [Linked views](../testing/transient-analysis-b10.md) use published outputs and the accepted-step summary. A minimum outside those outputs provides no complete state. A path profile follows network connections independently of flow direction. Any network-derived limit requires the corresponding revision.
- In windows narrower than 1,000 pixels, navigation overlays the content. Detailed tables may require horizontal scrolling within the table.
- The D/D+1 plan uses a supplied complete hydraulic state or an explicitly requested steady-state reconstruction on the same revision. Frozen D03 forecasts fill in withdrawals without nominations. Conversion depends on each node's allocated share of the series and the declared mass-specific gross calorific value. D03 hourly scores do not qualify the D and D+1 horizons. Drive energy covers periods bracketed by available observations. C09 valuation requires steady-state gas quality reconstruction, complete provenance accounting and declared charges. Comparison checks all accepted steps up to the cutoff and deliveries between outputs. The C04 balance gives total gross calorific energy of network inventory. Cost differences require comparable inventories in both mass and gross calorific energy. If this energy balance is absent or a legacy block straddles the cutoff without an intermediate fingerprint, cost difference remains unavailable. In the latter case, agreement over the past also remains unavailable. Individual results remain accessible. A C10 nomination without an issue date retains an unknown receipt time. An interrupted plan has no final inventory. [D/D+1 plan acceptance test](../testing/transport-plan-c10.md)
- D08 estimation-based initialization covers the D04 benchmark pipe, reconstructed at the physical start of D and still usable at decision time. Planning imposes inlet pressure from that state and takes withdrawals from nominations or the dated forecast. D04 state uncertainties do not propagate into plan uncertainty intervals. [Estimated-state acceptance test](../testing/transport-plan-d08.md)
- The [timeline](../testing/transient-timeline-b09.md) uses time zone rules available in the browser. The study file retains the UTC origin, declared source and physical seconds. The profile integral represents prescribed demand, distinct from the balance actually simulated. A dated day alone establishes no contractual rule.
- In the [editor](../testing/network-editor-b08.md), the component check covers connectivity and designated references. It determines neither device opening nor hydraulic feasibility. Coordinates are plotted as longitude and latitude. Splitting a pipe preserves total length and adds a node, which can alter the mesh. Results remain associated with the network used for calculation.
- The CSV table import format (`gazflow-tables/1`, [specification](../architecture/import-tables.md)) describes a network and steady-state case independently of GasLib. Machine and drive point tables supplement polynomial coefficients. This exchange excludes gauge pressures, boundary volume flows outside core normal conditions, energy flows, time profiles, events and calculation options. Normal volume flows use the core's reference conditions and omitted regulator droop defaults to zero. The importer reports both defaults. Element order follows file order, which can differ from an original GasLib file (roundoff differences only). The versioned GasLib-11 example uses the study controls from `gaslib11-service.json`. These controls are study assumptions absent from the published data.

Field equipment, imported data and contractual conditions require qualification for each study. GazFlow simulates and compares scenarios offline. Real-time control, SCADA monitoring and operational certification are outside its scope.

Approval on a protected server applies to a specific version of the reviewed archive. Several studies may share the abbreviated reference used to filter the recent list. Links and direct opening use the full identifier. Scientific criteria remain those of the study's model and benchmark. [D06 decision process](../testing/access-and-restore-d06.md)

The GasLib-40 summary imported into archives is a local, self-reported document. The UI checks internal consistency of its indicators. Reading logs, replaying the simulation and approving a server archive follow separate checks. Fuel ranges apply to the two simulated operating strategies and the protocol's integration methods. Costs and optimality remain outside this comparison. [GasLib-40 protocol](validation/transient/b14/choix40.md)

The [Bukacek correlation range](validation/hydrates-e08/rosee/bukacek/README.md) begins at 288.706 K and does not overlap
the R23 profile, which ends at 284.01 K. Supply the local dew point and
its uncertainty.

The R23 profile opened in archives uses the states declared in the file and checks their consistency and section continuity. Temperature comparisons apply exclusively to the modeled scenario of methane cooling with pure water. Physical possibility quantifies neither free water nor hydrate deposition. Use is limited to reviewing offline studies. [E08 assumptions and interpretation](model/hydrates-e08.md)

For an isolated pipe, [D02 offline estimation](model/12-offline-estimation.md) reconstructs two pressures and one flow for a quasi-steady pipe with a known coefficient. Verification uses an analytical solution. It does not extend to observability in a meshed network, equipment controls or transient regimes. Published intervals provide model confidence diagnostics and validation on an instrumented network remains open. The intervals are very conservative, and the coverage criterion of at least 90% places no limit on their width. The sensor conflict flag has no adjustment for multiple comparisons. In simulation it triggers without a fault in approximately 16% of 15 min windows sampled every second. Calibration offset uncertainty is asymptotic and assumes independent differences. Calibration requires at least ten coincident readings. The window residual is corrected for the two degrees of freedom of the straight line. The pipe estimator treats a declared flow without a standard deviation as exact because the frozen R12 acceptance archive declares it that way. Meshed estimation excludes injections without a declared standard deviation.

[Meshed network estimation](model/estimation-d02-mesh.md) accepts several coupled loops on a passive
horizontal network. It requires fixed topology, known coefficients and
known or measured injections at nonreference nodes. It can reject
reconstruction if losses fail to balance around every loop within 256
passes. The [synthetic acceptance test](../testing/estimation-d02-multiloop.md) covers neither dynamic storage nor
active machines. On a separate benchmark, [transfer between two H₂-SimNet scenarios](validation/series/h2-simnet-transfert/README.md) exceeds the 0.5 kg/s error cap despite good average coverage.
Operational forecasting and state reconstruction still require separate
qualification.
