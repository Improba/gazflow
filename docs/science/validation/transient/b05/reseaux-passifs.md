# Independent numerical reference on two passive networks TRR154

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

Three 24-hour simulations are consistent for GasLib-11 using the raw boundaries of TRR154 sampled every 60 seconds. For GasLib-40, both codes exit the common domain before the end of the day with the raw boundaries. A distinct reference case preserves all withdrawals from the 40 and records the three inlet pressures according to an explicit steady-state rule. It enables comparison of the two 24-hour trajectories.

## Common inputs and model

The GasLib `.net` files and both TRR154 `.bcd`/`.state` pairs are verified by their SHA-256 hashes. The three inlet pressures in each `.bcd` are constant. The acceptance test interprets values in `bar` as absolute pressures, with 1 bar = 100 000 Pa, following the existing TRR154 replay convention. The files give the three withdrawals on the 11 and the 29 on the 40 as negative values in `kg_per_s`. The code retains them as signed mass injections in kg/s and interpolates linearly between the 1 441 timestamps from 0 to 86 400 s. Boundary conditions and units are checked on input and then compared with the initial values. [TRR154 inventory and hashes](README.md) · [Authors’ data and report](https://www.trr154.fau.de/transient-data/) · [GasLib network files](https://gaslib.zib.de/data.html)

Both networks are flat. The lengths, diameters, and roughnesses of the 8 pipes in the 11 and the 39 in the 40 are preserved. The two stations in the 11 and the six in the 40 become equal-pressure junctions, consistent with their nearly zero initial pressure rise in these files. The acceptance test verifies an absolute pressure rise below 0.01 Pa. The valve `V01_N01_N03` in the 11, initially closed with zero flow, is removed. The withdrawals and imposed pressures remain associated with their original node via aliases. The curves and constraints of the stations, fuel consumption, and flow rates of replaced components are excluded from the common model.

The ideal homogeneous gas is isothermal at 288.15 K, and the isothermal speed of sound is 340 m/s. The relation `p = c²ρ` sets R to c²/T. The momentum equation conserves inertia, without convective or gravitational terms. For each pipe, the fully rough Darcy factor `λ = [2 log₁₀(3,7D/k)]⁻²` remains constant during the test. GazFlow receives the same effective factor through its test closure `PipeFriction::Constant` and per-pipe efficiency. Both methods recalculate their equilibrium consistent with this model and use the state TRR154 as an initial guess. The initial difference with the public file is measured separately. It is not used in computing trajectory deviations between the two implementations.

## Two independent discretizations

The Python reference assembles control volumes around pressure points. Near a junction, the volume assigned to the common pressure is the sum of the adjacent half-volumes. Flow rate unknowns are located at the centers of pipe cells. On a segment of length `h`, diameter `D`, and cross-sectional area `A`, integration is performed over this segment.

```text
dp_i/dt = c² / V_i · (injection_i + somme des flux entrants − somme des flux sortants)
dq/dt   = −A · (p_droite − p_gauche) / h − λ c² q |q| / (2 D A p_moyenne).
```

The port flow is reconstructed using accumulation of its half-volume. The code independently computes the initial equilibrium via a mixed resolution in `p²` and `q` with the integrated steady-equation of state, then solves the trajectory using Radau IIA with an explicit sparse Jacobian. Tests verify, on a pipe, the closed steady-state solution, the accumulation flow rate, the Jacobian, and the sign of the phase measurement. GazFlow uses the box scheme and TR-BDF2 with fixed time steps. The discrete equations, equilibrium resolution, and time solver are distinct.

GazFlow's maximum mesh sizes and imposed time steps are 5,000 m and 60 s, then 2,500 m and 30 s, followed by 1,250 m and 15 s. The Radau time step follows these same values with internal control on scaled variables `rtol=2e-8` and `atol=2e-10`. A restart every 300 s, including t = 0, compares node pressures, signed flow rates at both ends of each pipe, and total linepack. The balance recalls the discrepancy between linepack variation and integrated boundary mass. Over 24 hours, the phase and amplitude are computed on the first harmonic, with removal of the mean value and the last repeated point in the projection. The report also provides pointwise and quadratic norms in SI units and differences between refinements.

The [control contract](network-contract.json) defines the descriptive thresholds prior to the test. Absolute deviations are controlled at 5 000 Pa, 0.5 kg/s, and 5 000 kg, the phase at 0.05 rad, and the amplitude at 5%. Reference amplitudes below 100 Pa, 0.05 kg/s, or 100 kg according to the observable are excluded from phase and amplitude calculations. The signed balance residual is bounded to 0.01 kg at common outlets. The common domain ends at the first isothermal Mach number of 0.20. Radau locates this instant via a continuous event. GazFlow bounds it between two accepted time steps. These comparison bounds apply to this benchmark on passive networks.

## GasLib-40, reference case with raw withdrawals and measured pressures

The steady-state screen uses the instant when all published withdrawals reach their peak, at 21 600 s. It solves the system for `p²` with raw boundaries, including if some calculated pressure squares are negative. For the reference case, it searches for a common addition in `p²` at the three inlet pressures that makes the steady-state calculation compatible with a floor of 2 MPa and Mach ≤ 0.16 at the conduit ends. The minimal positive addition is rounded to the upper quantum of 10¹⁰ Pa². The shift of a single pressure square to all nodes preserves the flow rates of this steady-state equilibrium, since only pressure square differences are involved.

The raw calculation yields a minimum pressure square of −5,00031668 × 10¹² Pa² in this peak screen. The rule assigns an addition of 9.01 × 10¹² Pa² and inlet pressures that increase from 6.700 to 7.341662 MPa in the reference case. The withdrawal profiles, their amplitudes, and schedules remain those of TRR154. The reference case records the pressure boundaries and constitutes a distinct numerical case.

## Results on the core `bdd13c7`

The signed flow rate from the initial file is consistent with the `from`→`to` pipe orientation. End-point checks yield maximum pressure residuals of 0 Pa on node 11 and 2.37 × 10⁻⁷ Pa on node 40. Flow balancing with nodal injections from the file gives flow residuals of 3.55 × 10⁻¹⁵ and 6.48 × 10⁻¹³ kg/s. After common closure recalculations, the maximum variation relative to initial public pressures is respectively 86.80 and 350.96 kPa for the two raw variants. This variation characterizes the model change; it does not measure the discrepancy between the two implementations.

| 24-hour case | Cells | GazFlow time step | Maximum pressure (Pa) | Maximum port flow rate (kg/s) | Maximum inventory (kg) | Phase max (rad) | Maximum relative amplitude error |
|---|---:|---:|---:|---:|---:|---:|---:|
| Node 11, coarse | 88 | 1 440 | 62.36 | 9.657 × 10⁻⁴ | 23.115 | 2.936 × 10⁻⁴ | 3.225 × 10⁻⁴ |
| Node 11, medium | 176 | 2 880 | 15.58 | 2.412 × 10⁻⁴ | 5.774 | 7.339 × 10⁻⁵ | 8.050 × 10⁻⁵ |
| Node 11, fine | 352 | 5 760 | 3.90 | 6.030 × 10⁻⁵ | 1.444 | 1.835 × 10⁻⁵ | 2.013 × 10⁻⁵ |
| Node 40, measured, coarse | 244 | 1 440 | 773.23 | 2.903 × 10⁻³ | 71.299 | 6.914 × 10⁻⁴ | 4.822 × 10⁻⁴ |
| Node 40, measured, medium | 466 | 2 880 | 194.53 | 7.766 × 10⁻⁴ | 19.065 | 1.737 × 10⁻⁴ | 1.218 × 10⁻⁴ |
| Node 40, measured, fine | 910 | 5 760 | 51.74 | 2.687 × 10⁻⁴ | 4.935 | 4.624 × 10⁻⁵ | 3.240 × 10⁻⁵ |

All six trajectories from each code cover the 289 output times for both complete days and meet the comparison thresholds. The maximum inventory residual at common outputs is 5.04 × 10⁻⁵ kg for GazFlow and 2.70 × 10⁻⁸ kg for the reference. GazFlow reports one numerical factorization per complete simulation. On network 11, both codes compute a pressure at `exit02` below the 4 MPa minimum in the GasLib data. The first affected sample occurs at 3 900 s and the minimum is approximately 3.802 MPa at 28 800 s. On network 40 with raised supply pressures, the samples stay within the published nodal pressure bounds.

| Node 40, raw | Mach 0.20 Radau output (s) | GazFlow enclosure (s) | Last accepted instant for GazFlow (s) | Maximum pressure deviation from prefix (Pa) | Maximum flow rate (kg/s) | Maximum inventory (kg) |
|---|---:|---:|---:|---:|---:|---:|
| Coarse | 21 519.34 | [21 420, 21 480] | 22 020 | 12 741.45 | 1.182 × 10⁻² | 53.129 |
| Medium | 21 401.52 | [21 360, 21 390] | 21 885 | 4 705.44 | 3.411 × 10⁻³ | 14.108 |
| Fine | 21 356.75 | [21 345, 21 360] | 21 825 | 1 377.35 | 8.039 × 10⁻⁴ | 3.660 |

The common prefix of the 40 brut extends up to 21 300 s on the three grids. The worst pressure deviation of the prefix occurs at `sink_12` at this time. The coarse grid exceeds the 5 kPa bound. With the fine grid, the Radau event falls within the GazFlow enclosure. The GazFlow calculation continues until it fails the subsonic criterion in `pipe_18`. The prefix does not last a full period, so amplitude and phase metrics remain unavailable. The published nodal limits are held based on the common prefix samples.

## Reproduce the calculations

Starting from the root of the depot, place pinned files in the [manifest](sources.json), the two GasLib topologies installed by `scripts/fetch-import-corpus.sh`, and Python with NumPy 2.4.3 and SciPy 1.17.1. The original files and generated trajectories are stored in local directories outside the depot. The command `--save-to` requires a new directory and only creates the pieces after verifying their fingerprint and content. To reuse local pieces, replace `--fetch` with `--files /chemin/vers/les/fichiers`.

```sh
b05=docs/science/validation/transient/b05
sorties="$(mktemp -d)"
trr154="$sorties/originaux"
python3 "$b05/verifier-sources.py" --fetch --save-to "$trr154"
mkdir "$sorties/witness"
chmod a+rwX "$sorties" "$sorties/witness"
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
python3 "$b05/network-test.py"
for n in 11 40; do
  python3 "$b05/network-input.py" --size "$n" --trr154 "$trr154" \
    --network "back/dat/GasLib-${n}-v1-20211130.net" \
    --output "$sorties/case-$n.json"
  for grille in coarse medium fine; do
    python3 "$b05/network-reference.py" "$sorties/case-$n.json" \
      "$grille" "$sorties/ref-$n-$grille.json"
  done
done
python3 "$b05/network-pressure-screen.py" "$sorties/case-40.json" "$sorties/case-40-witness.json"
for grille in coarse medium fine; do
  python3 "$b05/network-reference.py" "$sorties/case-40-witness.json" \
    "$grille" "$sorties/witness/ref-40-$grille.json"
done
```

Compile and execute GazFlow in Docker. The command accepts only the truncated result of the 40 brut if a partial report has been written. The comparator then checks its status and prefix.

```sh
docker compose run --rm --no-deps -T -v "$sorties:/results" back sh -euc '
  cargo --config profile.dev.package.gazflow-core.opt-level=2 build --locked \
    -p gazflow-core --example b05_passive_network
  run=target/debug/examples/b05_passive_network
  for grid in coarse medium fine; do
    "$run" /results/case-11.json "$grid" "/results/gf-11-$grid.json"
    "$run" /results/case-40.json "$grid" "/results/gf-40-$grid.json" \
      || test -s "/results/gf-40-$grid.json"
    "$run" /results/case-40-witness.json "$grid" "/results/witness/gf-40-$grid.json"
  done
'
python3 "$b05/network-compare.py" "$sorties/case-11.json" "$sorties" "$sorties/report-11.json"
python3 "$b05/network-compare.py" "$sorties/case-40.json" "$sorties" "$sorties/report-40-raw.json" \
  --allow-prefix || { test "$?" -eq 2 && grep -q truncated_domain "$sorties/report-40-raw.json" || exit 1; }
python3 "$b05/network-compare.py" "$sorties/case-40-witness.json" "$sorties/witness" \
  "$sorties/report-40-witness.json"
```

Code 2, accompanied by a report `truncated_domain`, characterizes the prefix of the 40 brut. The comparator verifies the fixed contract, imposed pressures, and the presence of the domain exit in each code. The report retains shutdown dates, Mach ranges, prefix deviations, and trajectory fingerprints. The GasLib nodal pressure bounds are verified post-hoc and are not imposed by passive models. The volume-normal flow bounds from the original network require a distinct conversion convention and are not confronted in this acceptance test.
