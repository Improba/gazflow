# NoVa C06 · architecture selection and test R09

Decision C06. Retain the Rust enumeration and hydraulic replay in GazFlow. Allow an optional mixed ranking engine behind a versioned data contract. For this recipe, SciPy calls HiGHS outside the core computation. IPOPT remains the optional nonlinear solver for the existing NoVa path. This work package delivers a validation example and does not change the API or the crates dependencies.

## Responsibility boundaries

1. The formulation builds the choice domains from the network, validated alternatives, and unavailability constraints. The naming, model, tolerances, prices, and study data belong to the caller. A flow rate approximation is valid only for the formulation that declares it.
2. The mixed solver returns a candidate solution and its own resolution status. The prototype `gazflow-c06-candidate/v1` contract contains `case_sha256` (SHA-256 hexadecimal of the study bytes), `scenario` and `choices` (group identifier to alternative identifier). The study resolves these identifiers into `Switch` and full commands. The replay rejects an unknown or unavailable identifier. Auxiliary flows remain at the first stage. The Rust prototype receives the JSON envelope, checks the version, the fingerprint of the read bytes, and the scenario before enumeration. Only the exhaustive reference can request all configurations.
3. The steady-state calculation attempts the continuous point corresponding to the commands. `nova::verify` replays this point with the study model and nomination and verifies, in particular, absolute pressures, signed injections, structure limits, and envelopes. Only `VerifiedPoint` provides a verified point. The equal-service economic ranking retains only these points.

A first checked point is an operational result under the study conditions. A global optimality bound would require demonstrated relaxation and an objective comparable to the replayed cost. For this acceptance test, the mixed-model status, hydraulic point rejections, and convergence failures do not indicate any global physical impossibility. Independently proven mass or topology contradictions retain their validity within the existing engine.

## Reference, budget, and replay

The reference uses the true `nova::enumerate::enumerate_choices`, its stable order, and the same replay as the mixed path. The recall traverses the entire admissible set of the reference case even after successful execution. It publishes `examined`, `remaining`, the verdicts, and the best verified cost. In the prototype, an alternative solves only one steady-state point under fixed controls. The exhaustive scope is that of the available configurations of the reference case.

Both paths allow at most two replays per scenario. The first stage may call HiGHS up to twice, with 128 branching nodes and one call per invocation. The recipe fixes a computation thread, a HiGHS seed set to zero, and a relative optimality tolerance of the model at zero. Time serves as a diagnostic ceiling and may depend on the machine. A rejected or indeterminate candidate is excluded from subsequent proposals in this trial. After exhaustion, ceiling, or invalid exit, the report retains the reason. For future integration, the enumeration resumes with untried choices using the remaining budget. An exhausted budget preserves the trace of remaining choices and indeterminate cases.

Without SciPy or with `--without-milp`, the acceptance test directly returns the bounded Rust reference. No native Python module, MILP solver, or IPOPT solver is invoked along this path. The example knows how to solve the reference case via the base steady-state path. This base steady-state capability does not grant the base steady-state path the continuous optimization functions of IPOPT on more general assignments.

## Reference network and results

[Synthetic case versioned](cas-r09.json). Three nodes, one station, and a 10 km pipe. Inlet pressure 3 MPa absolute, station setpoint 4.2 MPa absolute. Outlet demand 40 kg/s (`−40 kg/s` in injection signed). Two alternative machines-piston and electric motor-with identical nominal curves and fictitious fixed costs of 12 and 15 units. The cost represents an operational decision for this reference case, independent of the calculated power. The positive flow rate `q_i` from each alternative serves the first stage. The model enforces `Σx_i = 1`, `Σq_i = 40 kg/s`, and `0 ≤ q_i ≤ 60 kg/s × x_i`, with `x_i` being binary and fixed at zero in case of unavailability. It minimizes the total cost followed by the lexicographic identifier. The 60 kg/s is a model classification parameter, without hydraulic envelope interpretation in certified hydraulic envelopes.

| Scenario | Exhaustive / mixed rejections | Verified lowest cost | Hydraulic observation |
| --- | ---: | ---: | --- |
| Nominal | 2 / 1 | 12 | Both machines provide the same service, outlet at 4,076,138.065 Pa absolute |
| Economical machine unavailable | 1 / 1 | 15 | Same pressure and same flow delivered by the backup machine |
| Terminal pressure minimum of 4.3 MPa absolute | 2 / 2 | None | Pressure margin −223 861.935 Pa for the two points |
| Two machines unavailable | 0 / 0 | None | Empty discrete domain for this station |
| Economic machine power capped at 1 MW | 2 / 2 | 15 | Point 12, capped, falls below its required terminal pressure of 3.9 MPa, with a margin of −629,750.588 Pa. Point 15 is verified |

Each retained point delivers 40 kg/s. The nominal case limits of 5 MW per motor use a constant curve with a coefficient expressed in kW. The mixed path saves a rejection in the nominal case. This case neither measures scaling, nor time gain on GasLib networks, nor real cost savings.

## Deployment and traceability

The benchmark was executed under Linux x86-64, Python 3.12.3, NumPy 2.4.3, SciPy 1.17.1, and embedded HiGHS 1.12.0. Reports carry the fingerprint of the fixture, Python and solver versions, the budget, the order of proposals, and replay results. An embedded distribution should also freeze the fingerprints of the wheels and image, preserve the real inventory of linked libraries and their license notices. [SciPy 1.17.1](https://pypi.org/project/scipy/1.17.1/) · [NumPy 2.4.3](https://pypi.org/project/numpy/2.4.3/) · [Source of `milp` used](https://github.com/scipy/scipy/blob/v1.17.1/scipy/optimize/_milp.py)

HiGHS 1.12.0 carries the MIT license. SciPy carries a BSD license, and the Python artifact includes other components whose license notices must be verified, together with those of NumPy, from the retained wheel. An external HiGHS executable could be considered after review of the selected package, while preserving the data contract. The prototype avoids distributing wheels and maintains the conditions specific to GazFlow. [License HiGHS 1.12.0](https://github.com/ERGO-Code/HiGHS/blob/v1.12.0/LICENSE.txt) · [License SciPy 1.17.1](https://github.com/scipy/scipy/blob/v1.17.1/LICENSE.txt) · [GazFlow Conditions](../../../../../LICENSING.md)

The current Debian Bookworm image installs `coinor-libipopt-dev`. Its package 3.11.9 notably documents the Common Public License 1.0, while the upstream branch 3.14 carries the EPL 2.0. A distribution review must therefore start from the actual version and linear solvers delivered. The acceptance test binary built without `nlp-ipopt` has no dynamic dependency to IPOPT. [Debian Bookworm Package](https://packages.debian.org/bookworm/coinor-libipopt-dev) · [Package License Notice](https://metadata.ftp-master.debian.org/changelogs/main/c/coinor-ipopt/coinor-ipopt_3.11.9-2.3_copyright) · [Upstream License 3.14](https://github.com/coin-or/Ipopt/blob/stable/3.14/LICENSE)

## Reproduce and verify

From the root of the repository, after preparation of the development image `back`. The Rust compiler runs within Docker. Results remain in a temporary folder. The first Python command with `-S` checks for the absence of SciPy. The second isolates the case where the mixed stage is explicitly disabled.

```sh
c06=docs/science/validation/nominations/c06
out="$(mktemp -d)"
export C06_REPO="$PWD"
docker compose run --rm --no-deps -T back cargo build --locked \
  -p gazflow-core --no-default-features --example c06_nova_replay
docker compose run --rm --no-deps -T back cargo test --locked \
  -p gazflow-core --no-default-features --example c06_nova_replay
cat > "$out/replay" <<'SH'
#!/bin/sh
set -eu
exec docker compose run --rm --no-deps -T back target/debug/examples/c06_nova_replay \
  "/app/${1#"$C06_REPO/"}" "$2" "$3" "$4"
SH
chmod +x "$out/replay"
python3 -S "$c06/compare.py" "$out/replay" "$out/unavailable.json"
python3 -S "$c06/compare.py" "$out/replay" "$out/disabled.json" --without-milp
python3 -m venv "$out/venv"
"$out/venv/bin/python" -m pip install --only-binary=:all: scipy==1.17.1 numpy==2.4.3
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 "$out/venv/bin/python" \
  "$c06/compare.py" "$out/replay" "$out/mixed.json"
python3 "$c06/check.py" "$out/mixed.json" "$out/unavailable.json" "$out/disabled.json"
```
