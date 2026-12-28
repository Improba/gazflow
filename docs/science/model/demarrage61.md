# Cost of parcel projection towards thermal cells

## Cases and comparison criteria

The [sharp startup](demarrage59.md) imposes exchanges from the outset on 100 m of pipe at flow rate. The [damped controller](demarrage60.md) retains the mesh of 477 axial cells and 20 radial cells per cell. The first step and minimum remain at 2 ms, while the maximum is at 4 s. The tracking of each accepted step preserves only the final state in the series at 20 s. The work package 60 recording, prior to adding the trajectory fingerprint, lasted 63.887 s and consumed 13 944 Kio of resident memory.

The change concerns data access. The comparison criterion is the identity of observed values at each step between executables on the same machine. The bounds of deviation from the standard work package 60 proposal, the adaptive estimation, acoustic control during the first 20 milliseconds, and per-step balance controls remain in force.

## Projection by successive intervals

In [gas field calculation](../../../back/crates/gazflow-core/src/transient/quality.rs), successive cells divide the parcel column according to cumulative hydraulic masses, reduced to parcel storage. Thermal averages require two integrals per interval-one for matter quantity and one for enthalpy with potential energy. Temperature is obtained by inversion at the cell's pressure and altitude.

Previously each integral started from the first parcel. The [read cursor](../../../back/crates/gazflow-core/src/quality/batches.rs) retains the index of the first still-useful parcel and the cumulative mass at its left boundary. If a cell cuts through a parcel, the next calculation recovers its original boundary. The cursor advances only when the parcel's right boundary is reached or exceeded. The second integral starts from the same position as the first. The mass sums and terms of both integrals maintain their addition order. No parcel splitting or grouping is added.

For M cells and N parcels, each traversal examines at most M + N parcels, counting repeated visits crossing a boundary. The traversal cost thus reduces from O(MN) in the worst case to O(M + N) with constant auxiliary memory. This result applies solely to interval reading. Hydraulic resolution, transport, and conduction retain their own costs.

The cursor traverses an immutable column while computing a pipe field. Each new evaluation, including after a prediction or rejection, restarts from the corresponding column. The flow direction does not affect the storage order. Isolated calls and mean evaluations without thermal transport continue from the beginning of the column. Only storage relaxation does not trigger this thermal traversal.

## Non-regression checks

The unit test compares successive reading against initial reading for each interval, in both parcel orders. Hydrogen contents, temperatures, and altitudes differ. One boundary coincides with a front, while another is one binary digit distant from the last digit. Cases also cover multiple parcels within a cell and multiple cells within a parcel.

The [startup benchmark](../../../back/crates/gazflow-core/tests/transient_multilayer.rs) continuously feeds SHA-256 with double-precision binary numbers in little-endian order. At each accepted step, it sequentially reads the date, normalized error, linepack, and absolute values of mass defects, parcel consistency defects, and total energy defects. Following this, it reads pressure and flow rate at each of the 478 points, then gas temperatures for the 477 gas cells, followed by solid cell temperatures for the 9,540 solid cells, in axial then radial order. This fingerprint does not cover rejected tests nor all fields from a restart.

## Results at 20 s

On the integrated version, the 143 unit tests of the kernel, including the cursor test, and the 28 short tests of the four targeted suites pass. The coupled startup and the two short acoustic controls are included. The [historical rejections](demarrage59.md#why-original-meshes-fail) at 100 and 10 m of parcel remain covered separately.

### First series on processors 0 and 3

Binary A corresponds to the base `3c6fa3e8` with the new benchmark, binary B to the same base with the cursor. The four runs use Rust 1.88.0 under Docker, profile `validation`, one test at a time, and affinity on logical processors 0 and 3 with a two-CPU quota. The machine is shared. Observations pertain to the test process only, excluding compilation. CPU time accumulates both user and system time. Peak residency comes from `wait4`.

| Order | Duration (s) | CPU time (s) | Peak resident (Kio) |
| --- | ---: | ---: | ---: |
| A1 | 62.739 | 62.705 | 14 856 |
| B1 | 58.094 | 58.073 | 14 540 |
| B2 | 70.252 | 70.228 | 14 660 |
| A2 | 61.898 | 61.856 | 14 892 |

Execution time decreases by 7.40% in the first pair and increases by 13.50% in the second. The average increases from 62.319 s to 64.173 s (+2.98%). The average peak resident drops from 14,874 to 14,600 Kio. Both B measurements are on either side of the 63.887 s reading from work package 60. Thus, this series is insufficient to establish a duration gain. The interval traversal is linear and the low memory footprint of the tracking is preserved across these runs.

A preliminary run of A took 67.07 s and 14,584 Kio. The first build of B restarted from cached binary A. This series was interrupted, then B was recompiled and the fingerprints of both executables were verified as distinct before restarting the four runs.

### Second series on processor 3 only

The same executables A and B bracket a variant C built separately with the same compiler and the same benchmark. The six successive runs are limited to logical processor 3, with one test thread and one computation thread. This test was decided after the first series. The durations of the two series are not grouped.

Variant C adds to B the [radial profile sharing](../validation/transient/demarrage61/profils.patch). Copies of a state read the same profile from memory with `Arc`. On the first write access, if the profile is still shared, `Arc::make_mut` duplicates it. The 138 unit tests of this isolated copy and the 28 short tests from the four sequences pass. A specific test checks the separation of histories at write and the fields of restart.

| Order | Duration (s) | CPU time (s) | Peak resident (Kio) |
| --- | ---: | ---: | ---: |
| A1 | 58.775 | 57.274 | 14 536 |
| B1 | 53.471 | 51.385 | 14 108 |
| C1 | 54.158 | 52.551 | 14 172 |
| C2 | 53.860 | 51.736 | 14 004 |
| B2 | 52.754 | 51.782 | 14 084 |
| A2 | 60.126 | 58.375 | 14 620 |

On these two variant runs, the average duration decreases from 59.451 s for A to 53.112 s for B (−10.66%), then increases to 54.009 s for C (+1.69% compared to B). B is faster than A in both pairs on this processor. The dispersion of the first series does not allow generalizing this gain to other execution conditions or other networks.

**The core retains B.** Sharing C's profiles increases the duration of both runs compared to B. Its resident peak increases by 64 Kio in the first pair and decreases by 80 Kio in the second. The average of 14,088 Kio for C versus 14,096 Kio for B shows no reproducible reduction. This counterexample concerns tracking that preserves only the final state. The effect on a complete history remains unknown.

### Numerical identity

The trajectory fingerprint of the ten runs from both series is `ac80115a4bf8497f8482e317442692721141f9cf176554649665b8ef1dfb7755`. The calculations yield 1,375 accepted steps, 137 rejections, and 9,072 stages. The maximum CFL floor reaches 1.598602 ms. The maximum normalized error is 0.999275. The maximum mass and gas/solid energy defects are respectively 6.30 × 10⁻¹² kg and 5.55 × 10⁻⁴ J.

| Quantity | A, B, and C at 20 s | Absolute deviation from the standard proposal of work package 60 |
| --- | ---: | ---: |
| Downstream pressure (Pa) | 2 999 988.568056 | 0.195911 |
| Upstream flow rate (kg/s) | 0.123673569 | 4.42 × 10⁻⁵ |
| Gas mass (kg) | 547.547693793 | 3.46 × 10⁻⁶ |
| Gas in the last cell (K) | 309.827437030 | 4.59 × 10⁻⁶ |
| First wall cell upstream (K) | 303.03004530141 | 8.39 × 10⁻¹⁰ |

The maximum downstream pressure and upstream flow rate amplitudes remain at 24.1366 Pa and 0,0305661 kg/s. The executable agreement confirms no numerical regression on this trajectory. The first 20 milliseconds also feature linearized acoustic control at 5%. The remainder of the transient lacks field measurements or analytical solutions here.

## Reproduction

Starting from the root of the deposit, with the backend image and the [project quotas](../../testing/cpu-budget.md), launch the short tests and the long case separately.

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation \
  -p gazflow-core --lib quality::batches
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer --test transient_multilayer_time \
  --test transient_adaptation57 --test radial_multilayer
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer damped_start_to_twenty_seconds \
  -- --exact --ignored --nocapture
```

To isolate the cursor cost, prepare two copies of revision `3c6fa3e8`. Copy the `tests/transient_multilayer.rs` file from work package 61 into both, and copy only the changes from `CellScan` of `src/quality/batches.rs`, its test, and the `src/transient/quality.rs` loop into the second copy. Exclude the isothermal merging changes from work package 63 to isolate this comparison. These paths are relative to `back/crates/gazflow-core`. Build both executables with profile `validation` and directly measure the long test processes outside compilation. Compare lines `trajectory sha256`, `endpoint`, and `startup`.

### Replay C without modifying B

From the root of a copy B, the following command prepares a temporary copy in the container and applies only the experimental patch to it. The compilation directory is also temporary. Choose an accessible logical processor instead of 3 if necessary. On the integrated branch, the same example also includes the other lots in the initial copy. To reproduce the isolated comparison, use the above-prepared B and copy the patch to its location under `docs`.

```sh
python3 -B scripts/cpu/budget.py --workers 1 -- taskset -c 3 sh -eu -c '
  tmp=$(mktemp -d)
  mkdir "$tmp/back"
  cp -R Cargo.toml Cargo.lock crates "$tmp/back/"
  ln -s /app/docs "$tmp/docs"
  ln -s /app/front "$tmp/front"
  cd "$tmp/back/crates/gazflow-core"
  git apply -p0 /app/docs/science/validation/transient/demarrage61/profils.patch
  export CARGO_TARGET_DIR="$tmp/target"
  cargo test --locked --profile validation --lib --test transient_multilayer \
    --test transient_multilayer_time --test transient_adaptation57 --test radial_multilayer
  cargo test --locked --profile validation --test transient_multilayer \
    damped_start_to_twenty_seconds -- --exact --ignored --nocapture --test-threads=1
'
```

Check the passage of `trial_detaches_before_writing_and_preserves_checkpoint_fields` and the trajectory fingerprint. This command checks only C. To measure the durations of the second series, keep the three distinct executables and launch them outside compilation with the same affinity in the order A, B, C, C, B, A.
