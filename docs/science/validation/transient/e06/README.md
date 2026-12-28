# E06 · Rapid transients and step rejections outside domain (R21)

## Failure on a branched network

The [methane benchmark at 51.3 bar](ramifie54/README.md) simulates simultaneous opening of two branches, tees, and thermal exchange with steel. With identical initial mass, the three-branch geometry rejects 44.9 g more than the straight pipe within the first 310.6 milliseconds. The [model](ramifie54/methode.md) operates outside the transport solver. Verification measurements are performed on a straight nitrogen pipe. An independent measurement on the branched network is missing for R21.

## Other tests

[Flow-dependent convection](branches53/README.md) · On twenty branches, the 24 passages are delayed. The [finite conductivity tank](cuve/echange53/README.md) remains a separate study.

[Air discharge on twenty branches](branches50/README.md) · [Sensitivity to thermal exchanges](branches50/thermique.md). Neither the 24 delays nor their evolution with valve opening are sufficient to validate a network failure.

[Expansion wave in an isolated tube](tube49/README.md) · [Comparison after reflection with the 16 sensors of test 11](tube49/mesures/README.md) · [Steel wall and real nitrogen](tube49/paroi/README.md)

[Compare discharge times of a tank](cuve/etude/README.md) · [Reflected waves on five air networks](retours47/README.md)

[Acoustic calculation independent of viscous and thermal losses](ondes46/README.md) · Small perturbations in two branched air networks.

[First jump and return on a tee and two crosses](te46/README.md) · The return direction depends on the termination of the short branch. Overlaid curves do not distinguish between the two models.

[Public measurements on branched networks and missing conditions](sources46.md)

The [steel tube](detente/thermique40/README.md) is used to compare 42 delays and 13 missing crossings on nitrogen. The [calculation of two lips](rupture40/README.md) separately examines reflection and mass rejected in perfect gas. The comparison on the tube does not assess the quality of the calculation on branches.

[Graphical comparison on methane and argon](detente/groves/README.md) · [Rejection and limits of the solver](../../../limitations.md)

**The domain of accidents remains unvalidated.** Acceptance test R21 verifies rejection of incompatible declarations and solver diagnosis. Comparisons of initial passages on nitrogen are performed on autonomous reference cases. The network solver remains without experimental validation of failure trajectory.

An [autonomous tank discharge benchmark](cuve/README.md) computes the sonic transition and return to perfect gas equilibrium. Thermal choice alters the confrontation with measurements. The benchmark does not model wave propagation in a pipe.

[Spatial comparison and sonic discharge balances](detente/trajet/README.md) separate numerical conservation from measured disagreement at distance.

The [startup benchmark](detente/amorcage/README.md) explains a pressure deviation at the outlet in the absence of friction. The analytical wave improves the minimum calculation but may degrade delays. It does not represent the actual disk opening.

## Scientific scope

The [experience report from GAZ-SYSTEM, SIMONE conference 2024, page 5](https://www.liwacom.com/fileadmin/Congress2024/Paper_08_2024_Vienna_A_training_system_for_gas_dispatchers_based_on_SIMONE_in_the_online_version_Maciej_Szeniawski_Gaz-System.pdf#page=5) describes the choice of layout, abscissa, opening diameter, and downstream pressure. It distinguishes between the instructor's work and the symptoms presented to the student.

The [local sheet](../../../../quickstart.md#prepare-a-rupture-drill) covers the geometric preparation. It contains no pressure evolution. It is not a SIMONE exchange file. Loading a results archive does not change the network selected for this sheet.

- The [reader](../../../../../front/src/utils/ruptureExercise.ts) accepts up to 128 consecutive regular pipes without cycles. It excludes punctual components and leaves a 1 mm input margin around the ends to avoid assigning a node failure to a pipe segment.
- Abscissa is expressed in km from the trace origin, cumulatively summed over pipe lengths. For a pipe traversed in reverse, the reader subtracts the local abscissa by its length to return to the recorded direction. The hydraulic direction of flow is not assumed.
- The hole diameter, strictly positive, does not exceed that of the pipe. A diameter equal to 10% of the internal diameter represents 1% of the geometric cross-section. This ratio provides neither a discharge coefficient, nor an effective area of a nozzle, nor a flow rate.
- The JSON sheet `gazflow-rupture-exercise/v1` is limited to 64 KiB. The network identifier and fingerprint must match. The format and geometry are re-verified upon reading. The sheet is not signed. Protect the network identifiers and exercise parameters during sharing.
- The [Chromium test](../../../../../scripts/test-vessel-browser.cjs) selects a pipe, exports it, deletes it, reloads the sheet, and then rejects a different revision without performing a simulation. The [trace tests](../../../../../front/src/utils/ruptureExercise.spec.ts) include reversed direction, cycles, junctions, and units.

![Exercise on GasLib-11 at mid-length of a 55 km pipe](../../../../assets/exercice-rupture.png)

To go further, it would be necessary to predict pressures at network sensors after opening and compare them with reserved measurements. The [return tests](retours47/README.md) explain why comparisons on the front line are insufficient.

## Scientific scope

The [model limits](../../../limitations.md) assume an intact pipe, a monophasic gas, and a subsonic flow regime. The thermal assumption involves a low Mach number. The [acoustic tests](../l6-synthetic.md) and the [references B05](../b05/README.md) neither qualify compressible shocks, ruptures, nor phase changes. Classifying a signal as anomalous on benchmark D05 validates no physical accident law.

A rapid control action may belong to the computational domain. Its duration alone is insufficient to determine its validity. For an [inertial cell](../../../model/02-pipe.md), the calculation of the time step lower bound verifies at both ends that the isothermal wave speed `c_T` is finite and strictly greater than the absolute value of the gas velocity. The control applies to the evaluated state. It does not guarantee the detection of a shock or a phase transition along the entire trajectory. Cells with algebraic momentum do not possess this wave speed bound.

Each implicit stage must also remain within the available interval with a duration exceeding `Δx / (2 min|λ|)`. This constraint depends on the mesh and model characteristics. A rejection for this reason does not indicate any accident. Conversely, convergence does not qualify a computation outside the domain.

## Independent verification

The [analytical expansion reference case](detente/README.md) provides an initial comparison with measured passage times recorded on five nitrogen sensors. The sonic hypothesis at the outlet exceeds the solver network domain. The [real gas variant](detente/gaz_reel.md) measures sensitivity to the equation of state. Both studies are independent and the domain remains unchanged.

## Experimental references examined

The notices and publications are supplemented by an [audit of the original test 11 spreadsheet](azote/README.md). Its 52 pathways contain 1,468,263 measurements. The internal pressure and fluid temperature clocks coincide only at 400 instants. A line-by-line comparison would thus mix distinct times. The audit focuses on the data and its metrology. It validates no computed trajectory. The raw spreadsheet remains outside the repository.

The [tube comparison](tube49/mesures/README.md) uses only pressure sensors, with 51 data points per sensor. To extend this test to the network, two configurations are distinguished. A compression wave entering a tee from a reservoir verifies shock transmission. A discharge through an opening into an already pressurized network verifies expansion, branch reflections, and mass rejection. The [branch benchmark data record](sources46.md) specifies the missing data for this second configuration.

| Public reference | Useful observation | Transposition limit |
| --- | --- | --- |
| [Hydrogen under pressure in a tee, 2023](https://www.sciencedirect.com/science/article/pii/S0957582023001210) | Disk rupture connects a hydrogen reservoir to a tee initially filled with air. Pressure curves are compared on the trunk and branch. | The shock propagates through the air downstream. To study expansion on the pipe side, pressure drops in branches containing compressed gas before rupture would need to be measured. |
| [Castier et al., data v1, 2020](https://data.mendeley.com/datasets/7vny6sh8j2/1) and [Jawad et al., 2020](https://doi.org/10.1016/j.psep.2019.11.032) | Pressures and temperatures in two connected reservoirs, with air or helium. The study considers wall interactions. | The [autonomous reservoir in GazFlow](../../../model/11-reservoir.md) imposes fixed temperature and volume. Transfer between two reservoirs with thermal variations falls outside this representation. |
| [Munkejord et al., SINTEF data, 2020](https://zenodo.org/records/3928227) and [authors' analysis](https://www.sintef.no/en/publications/publication/0198cc679abc-c685034e-8c7e-4a5e-92c6-96ba7303a304/) | Pressure and temperature measurements in a tube. Tests 3 and 4 involve CO₂ initially at 4.04 MPa and 10.2 °C, and then at 12.54 MPa and 21.1 °C, respectively. The reference test 11 uses nitrogen at 5.13 MPa and 10.0 °C. | The authors observe pressure plateau discrepancies between measurements and calculations at equilibrium in the presence of two phases. Even for the reference case, compatibility of boundaries, thermal conditions, and operating mode across the entire retained interval must be verified. |
| [Log et al., 2025](https://www.sintef.no/en/publications/publication/0198cc97c0e7-08a4c390-91e0-4aae-88f6-6bfe9e7eb670/) | Strong temperature gradients in space and time, indicators of solid CO₂. | The models examined by the authors do not reproduce all these gradients. GazFlow does not represent a solid phase. |
| [Almeida, test 04 with compressed air, figure 6.26](https://archivum.grupomarista.org.br/pergamumweb/vinculos/000093/000093dc.pdf#page=190) and [2021 article](https://doi.org/10.22161/ijaers.810.13) | Isolated network from the compressor, purged by VB3, five pressures, [side plans](https://archivum.grupomarista.org.br/pergamumweb/vinculos/000093/000093dc.pdf#page=255) | Flow meter removed. The approximate duration of manual opening does not provide a synchronized measurement of the flow cross-section. |

For test 04, the [published comparison](https://archivum.grupomarista.org.br/pergamumweb/vinculos/000093/000093dc.pdf#page=223) adjusts the time axis. The temporal origin of the measurements should be established before noting delays. The assumed opening law used in the authors' calculation cannot serve as an independent measured setpoint. The consulted sources do not provide synchronized raw time series. No further conclusions about the accident dynamics follow.

The SINTEF benchmark provides the most detailed reference for this selection. The [experimental description by Munkejord et al., §2 and §4](https://sintef.brage.unit.no/sintef-xmlui/bitstream/handle/11250/2770324/Munkejord2020doc_publisert.pdf?sequence=1) describes a tube of approximately 61.67 m in length, with an internal diameter of 40.8 mm, closed at one end and equipped with a rupture disk at the other. Rapid measurements include 16 pressure sensors sampled at 100 kHz and 23 thermocouples sampled at 1 kHz. The estimated uncertainty on pressure reaches 60 kPa. For test 8, the authors estimate that the thermocouples respond in approximately 30 ms during the initial drop. Thus, the sampling rate is insufficient to establish the precision of the phase change instant. The discharge device already deviates from qualified facility laws.

Any extension requires an independent expert review and a documented representative test. Before comparison, initial and boundary conditions, pressure units and references, geometry, wall exchanges, composition and phases, clocks, bandwidth, and measurement uncertainties must be verified. Observable quantities and thresholds must be predefined, independent calibration tests must be reserved, and mass and energy balances, as well as spatial and temporal convergence, must be checked. No additional physical acceptance threshold is established here.

## Software acceptance test

From the root of the repository, on the isolated Docker test bench, run the [API test](../../../../../back/crates/gazflow-server/tests/rapid_transient_domain.rs).

```sh
docker compose run --rm --no-deps back cargo test -p gazflow-server --test rapid_transient_domain
docker compose run --rm --no-deps back cargo test -p gazflow-study scheduled_actions_preserve_their_commands_on_round_trip
```

The test uses an in-memory router and a fictitious horizontal pipe of 1,000 m in length over one cell, with an internal diameter of 0.5 m. The perfect gas is at rest at 300 K and 5 MPa absolute, with `R = 500 J/(kg·K)`. Integration is performed using an implicit Euler method. The criteria are as follows.

| Input | Required output |
| --- | --- |
| 10 s reference case | Convergence up to 10 s |
| Addition of `closure.phase` equal to `two_phase`, or of `liquid_volume_fraction` equal to 0.1 at a point in the initial profile | HTTP 400. The reason identifies the field and recalls the requirement of a single-phase gas |
| Scheduled event with `action` equal to `rupture` | HTTP 400. The precise reason is the assumption of an intact pipe. |
| Unknown field without link to the domain or unknown action | Scheme error with the wrong name |
| Horizon reduced to 0.2 s at rest | Diagnosis of `ill_posed` with `inverse CFL` and `pipe[1]`. The minimum time step is approximately 1.291 s for this cell |
| Artificial initial profile at 1.1 times the isothermal speed of sound | Diagnosis of `ill_posed` with `subsonic isothermal characteristic speed` and `pipe[1]` |

The three out-of-domain declarations are rejected during direct mode and flow mode reading and during persistent queue submission. Neither task nor archived result should remain. These additional fields are strictly forbidden regardless of their values. Only the literal programmed action `rupture` receives this particular pattern. No automatic deduction is derived from a curve, a facility name, or a comment

The [event conversion test](../../../../../back/crates/gazflow-study/src/schedule.rs) re-reads and serializes each action of the contract, `open`, `close`, `regulate`, and `station`. The resulting JSON object must remain identical, including commands

Both engine diagnostics arrive in an HTTP 200 response that can be archived. The test requires zero accepted time steps, no accepted final time, and an empty output list in both cases. This criterion aims for rejection at the initial state. If a study is interrupted later, the previously accepted steps remain distinct from the uncalculated continuation

## Pattern restitution

The [transient page](../../../../../front/src/pages/TransientV2Page.vue) displays the HTTP error in an alert via [the formatter](../../../../../front/src/utils/importError.ts), which preserves the field and the reason. The final diagnosis feeds the [summary](../../../../../front/src/components/TransientSummary.vue) even when no step has been accepted

The [Chromium route](../../../../../scripts/test-e06-browser.cjs) requires a disposable local server serving both the frontend and API from the same origin, along with Playwright and Chromium within the recipe container. It reuses the [fictional 20 km pipe](../../../../testing/corpus/synthetic/odre/conduite.net) if its fingerprint is present or imports it from the benchmark database. In protected mode, set `D06_TEST_DIRECTORY` to the temporary directory containing file `editor.token`. In anonymous local mode, omit this variable. Set `PLAYWRIGHT_MODULE` if the module is installed outside Node's search path.

```sh
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 node scripts/test-e06-browser.cjs
```

The route first requests mode `two_phase` and requires an HTTP 400 rejection error without an identifier or calculation summary. After removing the declaration and reducing the horizon to 0.2 s, the summary must mention `inverse CFL at tube[1]` and the absence of accepted steps. The corresponding archive must be readable.

The test reopens this archive and then requests a `rupture`. The new rejection must display its own message, remove the previous summary, its export actions, and the link to the prior calculation. A separate read of the previous archive must always return the same diagnosis. Protected mode uses direct calculation; anonymous mode uses the flow.
