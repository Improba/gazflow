# Passive Euler transfer protocol for the Newton stopping test

This protocol precedes execution. Keep the [one-cell regression](review97.md)
separate. The claim under test is that `NewtonPolicy::Verify` cannot accept
a passive Euler state on the strength of a small correction from a previous
time step when the full correction using the current Jacobian exceeds the
unchanged step tolerance. A missed above-threshold impulse on either graph
would refute transfer. This is analytical verification of discrete equations.
It says nothing about errors in continuous wave propagation, changing active
sets, coupled gas properties or agreement with measurements.

## Inputs and prediction

Use horizontal frictionless inertial pipes with one cell per edge and no
convection, ideal methane with prescribed R = 512 and cp = 1792 J/(kg K),
isothermal at 256 K. Initialize each port at its node pressure with density
p/(RT). Write p = P + s k d in Pa, repeating each graph with s = +1 and
s = −1. Hold only the boundary pressures fixed. All interior nodes have
unknown pressure and zero prescribed injection. Each edge starts with the
same signed flow at both ports. Dimensions below are in metres.

* **Fork.** P = 2²¹, d = 2⁻¹⁸, first step 1/16 s. Prescribe a (+1),
  b (−1) and c (−1), with free j (0). Parentheses give k. Start at zero flow.
* **Bypass.** P = 2²², d = 2⁻¹⁹, first step 1/8 s. Prescribe a (+2)
  and b (−2), with free x (+1), z (0) and y (−1). Start with a circulation
  of 1/8 kg/s around x to z to y to x for both pressure polarities.
  This makes one path carry flow against the pressure drop.

| Graph | Edge | Length | Diameter | Initial kg/s | Signed share |
|---|---|---:|---:|---:|---:|
| Fork | a to j | 25 | 1 | 0 | 1 |
| Fork | j to b | 25 | 0.5 | 0 | 1/4 |
| Fork | j to c | 18.75 | 0.75 | 0 | 3/4 |
| Bypass | a to x | 25 | 1 | 0 | 1 |
| Bypass | x to y | 25 | 0.5 | −1/8 | 1/2 |
| Bypass | x to z | 12.5 | 0.5 | 1/8 | 1/2 |
| Bypass | z to y | 12.5 | 0.5 | 1/8 | 1/2 |
| Bypass | y to b | 25 | 1 | 0 | 1 |

At unchanged pressures the [box balance](../model/02-pipe.md#transient-isothermal-cell)
requires equal port flows on each edge. Dividing momentum by twice the
mean pressure gives the increment h A (p_from − p_to)/L at either port.
The table therefore predicts s h d π/100 times the listed share. At each
free node the shares balance, as do the initial flows, so the proposed
pressures solve the network equations. This is also the full Newton
correction at the initial state, since it changes only flows and the
equations are affine in those variables. A retained first-step Jacobian
instead predicts the first-step increment at that same state.

Set the second duration to 1.5 times the first. Both exceed the cell
floor L/(2√(RT)). With a 1 kg/s reference and all flows below unity the
maximum scaled corrections are about 7.49 × 10⁻⁹ and 1.12 × 10⁻⁸.
They straddle the default 10⁻⁸ step tolerance. The small first increment
may legitimately remain unapplied. Always measure the second increment
relative to the saved first state.

## Acceptance before execution

Run both `Auto` and `Verify` for both signs on each graph. After the first
step compare the continuing session with a new stepper starting from the
identical saved state. Record maximum absolute port increment error, reported
step and numeric factorization count for all 24 solves. Require a factorization
at startup and restart. Report whether the continuing session refactors.
Do not require a particular miss or work count on the continuing Auto path.

* Require convergence, reported step at most 10⁻⁸, pressure deviations at
  most 10⁻⁹ Pa, absolute linepack balance error at most 10⁻¹² kg and net
  imbalance at each free node at most 10⁻¹² kg/s throughout.
* For every restart and continuing Verify solve require every port increment
  within 10⁻¹⁵ kg/s of the prediction. This allows rounding of the 1/8 kg/s
  circulation while distinguishing even the smallest branch signal. Require
  warm and restarted Verify flows to agree within 2 × 10⁻¹⁵ kg/s.
* On the first step and continuing Auto path allow at most the magnitude
  of each predicted increment plus 10⁻¹⁵ kg/s in absolute error. Keep any
  missing solve or violated bound as a failure. A passing control alone
  cannot establish the claim.

Run in the backend Docker environment from `back/`.

```sh
cargo test --locked --profile validation -p gazflow-core \
  --test transient_transfer98 -- --nocapture
```

## Outcomes on the two transfer graphs

All 24 solves met the specified criteria. The initial maximum increment
error was 7.49015 × 10⁻⁹ kg/s or less for both policies on both graphs.
They both allow that small impulse to be missed. On continuation Auto
reused the LU and returned no change, missing up to 1.12353 × 10⁻⁸ kg/s.
Verify recovered the second impulse with at most 1.66 × 10⁻²⁴ kg/s
error on the fork and 1.20 × 10⁻¹⁷ kg/s on the bypass. Both signs
passed. Both policies met the same error bounds on restart. At the second
step Verify needed two numerical factorizations on continuation and on
restart. Auto needed zero on continuation and one on restart.

## Additional cost and transfer study

Repeat the [168 known simulations](generated78/protocol88.md) with
Verify at the same tolerances, on the same TR-BDF2 grids. Keep the
original gap and continuous-solution budgets. Compare all 144 pairs,
the 24 original inventories and 534 local signals. Record unavailable
pairs, factorization counts and failures. The new policy targets a
local stopping property only. The first small impulse can still be
missed. A comparison with the archived Auto and Refine counts tests
whether verifying only converged candidates is cheaper than refining
every stage. This is a count comparison, not elapsed time.

All 168 Verify runs completed. Verify passes 131/144 pairs. All 72
representation pairs pass, as do all 24 half-size pairs, 12/24
double-size pairs and 23/24 signed amplitude pairs. In the last two
groups the largest flow gaps are 3.87 × 10⁻⁸ and 1.05 × 10⁻⁸ kg/s,
above 10⁻⁸. The same 367/534 signals and all 24 inventories miss their
continuous-solution budgets. Verify required 25,958 numerical
factorizations against [716 for Auto and 76,440 for Refine](../model/scaling87.md).
It improves on Auto's 73/144 pairs but remains costly and falls short
of Refine's 144/144. Keep the default policy.

From `back/` in Docker, reproduce the candidate report with

```sh
cargo test --locked --profile validation -p gazflow-core --test generated_networks \
  emit_verify98 -- --ignored --nocapture > /tmp/verify98.log
cd ../docs/science/validation/generated78
python3 -B - <<'PY'
from pathlib import Path
import paired88, score
runs = paired88.evaluate(score.records(Path('/tmp/verify98.log')), 'Verify')
print(paired88.comparison({'Verify': runs}))
paired88.summarize('Verify', runs)
PY
```
