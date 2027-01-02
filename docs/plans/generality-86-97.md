# Generality of the hydraulic solver

Reference `623c3cdf`. The question is whether changing the representation,
scale, regime or discretization of a study preserves the appropriate
physical laws and numerical orders. Do not select a solver by network
identity. A tighter nonlinear residual, a closed mass balance and a small
error against an independent solution are three distinct observations.

## Decisions fixed before the campaign

| Work | Hypothesis and implementation | Falsification or control |
|---|---|---|
| 86 | Separate mathematical constants, policy thresholds, physical data and resource limits. Inventory numerical decisions in the core. | Record provenance and domains, expose unreviewed thresholds and identify changes to the inventory. |
| 87 | Analyze pressure, flow and continuity scaling under a change of network and signal scale. | Keep the original absolute and relative tolerances in the generated network study. |
| 88 | Additional numerical work at a converged state can reduce algebraic error. | Check residuals, completion, representation, sign and scale transformations. Keep the existing policy as a control. |
| 89 | A hard threshold in cell count can change the treatment of a pressure front. | Vary the discretization around the transition and keep the original controller as a control. |
| 90 | Use propagation physics to assess smoothing needs. | Examine dissipation, phase, precursor and overshoot separately. A smaller peak alone is insufficient. |
| 91 | Isolate spatial and temporal truncation before interpreting an observed order. | Use fields with zero truncation in the other coordinate, with the actual step floor. |
| 92 | Substitute manufactured states into the implemented cell equations. | Derive the forcing independently and measure defects at each implicit stage for both flow signs. |
| 93 | Generate equivalent networks by transformations of the pipe equations. | Compare both the original and the transformed signals with an analytical reference. |
| 94 | Low density contrast can conceal composition and thermal errors. | Compare a fresh replay with the predicted gas and separate accepted conservation ledgers. |
| 95 | The constitutive law should depend on equipment behavior, independently of import format. | Preserve serialized contracts, native and imported station behavior, and decisions at zero flow. |
| 96 | Reduce assembly work without altering equation order. | Require complete trajectory identity, check single and multiple worker behavior and retain timing misses. |
| 97 | Assess transfer on networks reserved before solver changes. | Freeze inputs and criteria before evaluating the candidate. Keep every failure, including unavailable pairs. |

### Evaluation policy

Commit protocols before running each experiment. Leave experimental
methods outside the default path. No tolerance changes, new benchmark
conditions in the solver, or changes to the hosted CI budget. Repeat
the [paired network study](../science/validation/benchmarks/d14-full-networks/friction85/README.md)
on the baseline and final solver with separate Cargo targets. Pin both
binaries to CPU 16 on the same host, one worker with both storage laws,
one excluded warm-up pair and eight alternating measured pairs each.
Require complete agreement across all 36 runs, no more than 20% regression
of median time and record the 2 s objective separately. Repeat only if
the experiment is invalid, documenting the reason. No retuning on the
reserved networks. Record negative outcomes and separate evidence from
synthetic inputs, code comparisons and measurements. Test the Rust
workspace, native solver checks and offline references locally.

## Outcomes and engineering decisions

The [validation matrix](../science/validation/README.md#work-packages-86-to-97)
lists each result and its evidence. Candidate `a6348e46` was evaluated
before the constant-command experiment. Its solver code is retained. No analytical acceptance limits
were changed.

* **86, 95.** The [inventory](../science/validation/constants86/README.md)
  tracks named scalar settings and selected defaults. The
  [station equations](../science/model/04-stations.md#bypass-equations-and-catalogue-conventions)
  use physical laws independently of catalogue spelling. Keep stored
  names for compatibility.
* **87, 88.** [Guarded refinement](../science/model/scaling87.md)
  passes 144/144 transformations but requires over 100 times as many
  numerical factorizations in this study. Keep it opt-in. The
  [reduced pressure system](../science/validation/generated78/schur87.md)
  reproduces its discrete results. The same 367/534 signals still fail
  against the continuous solution, even after independent elimination.
* **89 through 92.** The [front study](../science/validation/front90/README.md)
  finds a trade-off between peak suppression and spreading. Keep the
  alternative smoothing triggers experimental. All 120 checks of
  [local truncation](../science/validation/manufactured92/README.md)
  pass on smooth fields. They provide no order guarantee at a jump.
* **93, 97.** The [reserved experiment](../science/validation/holdout97/README.md)
  still fails on two matched branch comparisons and on fine-grid
  wave and inventory accuracy. A separate [constant-command correction](../science/validation/holdout97/constant-boundaries.md)
  passes on two independent passive networks but fails an active station
  startup. The [transfer rule](../science/validation/README.md#generalizing-a-correction)
  rules out treating it as a general fix. The candidate was withdrawn.
  Keep the original result visible and use new cases for future holdouts.
* **94.** [Stage replay](../science/model/coupling94.md) exposes a
  composition and temperature defect hidden by near-equal density. Its
  optional correction remains experimental pending independent networks
  and an independent pressure reference for blends.
* **96.** [Single-worker assembly](../science/model/assembly96.md)
  fuses local evaluation and ordered scatter on eligible implicit boxes.
  Keep the split path for mixed equipment and multiple workers.
  See the [paired comparison](../science/validation/benchmarks/d14-full-networks/assembly96/README.md)
  for trajectory and timing checks.

## Scientific review

The [review dossier](../science/validation/review97.md) adds an independent
graph solution, a fresh versus reused tangent test, a pure methane pressure
reference and a front sampling control. The solver and original scientific
thresholds remain unchanged.

## Local verification

Both `cargo test --locked --workspace --no-fail-fast` and the same
command with `--profile validation` pass in Docker. Before the follow-up review each ran
1,065 tests and skipped 64 marked ignored. After adding two review tests
the complete validation profile passes 1,067 with 64 ignored. Both
affected test binaries also pass in the default profile. The counts
overlap. Separate native and prefix checks, strict workspace Clippy,
offline Python
controls and the documentation audit passed. Passing software checks
includes reproducing negative scientific results. The ignored studies
reported above were run separately under their own protocols.

The next accuracy question is how the scheme transports a disturbance
over many cells and across junctions. Compare phase, spreading and
inventory against exact propagation at fixed physical times, separating
time and space refinement where the step floor permits. Tightening a
nonlinear residual alone cannot remove the measured discretization error.
