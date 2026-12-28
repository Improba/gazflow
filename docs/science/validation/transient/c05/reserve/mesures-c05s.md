# C05S · Measurements from December 17, 2026 on GasLib-4197

**C05S passes its numerical check. The fully open scenario fails pressure control checks.** The two additional outputs from the [C05S protocol](split.md) allow recovering the 324 observations of the reference at 256, followed by completing the day with a shared reserve. The rejection of the reference at 256 and the rejection of the first reserve C05R are retained.

## Four logs, three full days

The four runs use the same GasLib-4197 corpus, the same naming `hot_2476`, the C05 withdrawal profile, and 4,292 cells. Peaks are observed on accepted states, up to the last step of each line.

| Test | Last instant (s) | Accepted steps | Hourly outputs | Parcel peak | Peak per pipe | Cumulative hydraulic defect (kg) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Raw run | 86 400 | 808 | 24 | 806 433 | 13 511 | +3.646 × 10⁻⁸ |
| Ceiling at 256 | 81 225 | 324 | 22 | 8 635 | 256 | +8.408 × 10⁻⁹ |
| C05R | 86 400 | 350 | 24 | 8 867 | 273 | +9.014 × 10⁻⁹ |
| C05S | 86 400 | 344 | 24 | 8 836 | 277 | +1.057 × 10⁻⁸ |

At the 256 ceiling, the next attempt fails in `pipe_1213` due to an inadmissible input fusion. The [first reserve](README.md) directly reaches 81,300 s at step 323. Its first 322 observations match, then the time instances diverge. C05S reaches exactly 81,150 s and 81,225 s at steps 323 and 324. All common fields of the 324 records at 256 are identical, except for duration and memory. States are computed without interpolation. Out of 344 observed steps, the benchmark retains 26 detailed outputs, including the 24 hourly outputs. It records 39 rejected attempts, one step reduction, and 728 stage resolutions.

The first exceedance of 256 in an accepted state occurs at 81,375 s in `pipe_1213` with 258 parcels. Only `pipe_2247` also uses the reserve, starting at 85,800 s. The shared peak at 86,400 s amounts to 24 places out of 128, i.e. 18 and 6 above 256. The histograms cover at each time step the 3,537 non-empty pipes and respect the per-pipe limits of 384 and the total limit of 10,611. These bounds apply to accepted states.

## Observed balances and discrepancies

The largest hydraulic defect on a C05S step is 1.859 × 10⁻⁹ kg. The final cumulative defect satisfies the absolute threshold of 10⁻⁷ kg. The transport log has its own [relative criterion of 10⁻¹⁰](protocol.json). For mass and each constituent, the defect equals the final inventory minus the initial inventory and injections, plus withdrawals and fuel. The scale is the maximum of the two inventories and the sum of the three integrated flows.

| Transport balance C05S | Maximum absolute value per step | Daily cumulative value |
| --- | ---: | ---: |
| Mass (kg) | 6.600 × 10⁻⁷ | −1.043 × 10⁻⁷ |
| Maximum absolute value per constituent (mol) | 9.713 × 10⁻⁶ | 1.335 × 10⁻⁵ |

The inventories are exactly sequenced in the log. Seven out of the 21 molar locations have non-zero values during the test. Over steps and the daily period, the maximum relative defects at non-zero scale amount to 7.43 × 10⁻¹⁵ in mass and 8.25 × 10⁻¹⁵ in molar quantity. The maximum discrepancy between transport inventory and hydraulic inventory reaches 3.874 × 10⁻⁷ kg. The detailed logs for crude and 256 ceiling do not contain these records.

At the 24-hour common periods with the crude, the maximum absolute discrepancies reach 74.064 kg on inventory and 10.316 Pa on the minimum pressure at 20 h, 5.469 Pa on the worst margin at 17 h, and zero on the maximum pressure. Between C05R and C05S, the inventory differs up to 13.897 kg at 23 h. The fingerprints of node-couple and overflow direction coincide at the common hours between C05S and each reference case. These comparisons do not demonstrate equality of fields, compositions, or trajectories between two outputs.

The nodal pressures of C05S range from 9.112888 to 10.104224 MPa absolute. Between step 698 and step 702, 701 nodes are outside acceptable limits at the accepted step, with the worst margin being −9.254691 MPa. The accumulated 241,130 pressure oversteps across steps do not represent distinct durations or numbers of nodes. These observations suffice to reject this fully open control setting. Feasibility under other controls remains open.

## Conditions and traceability

| Test | Time at last recorded step (s) | Peak VmHWM recorded (Kio) | Peak group size (bytes) |
| --- | ---: | ---: | ---: |
| Raw run | 34 664.00 | 2 400 044 | 2 980 433 920 |
| Ceiling at 256 | 177.94 | 342 056 | 388 620 288 |
| C05R | 306.79 | 354 348 | 403 443 712 |
| C05S | 296.43 | 378 180 | 418 750 464 |

A single run in optimized mode, with a limit of 12 Gio and no OOM event. The time spans from initialization start to the last recorded step, excluding compilation and import. The two [reference cases C05](../README.md) started with four authorized CPUs and four Rayon threads. The raw data includes a 423.66 s suspension after step 668, at 79,200 s, and CPU sharing periods from recording 786 to 85,183.49 s. The published value includes the entire suspension period. Both reserves used a two-CPU quota without reserved affinity and two Rayon threads on a shared node. The intended isolation for performance comparison is therefore not ensured. The executables also differ between campaigns. These durations do not allow for a speedup quantification.

To [replay the check](split.md#verdict-and-replay), keep the original logs and their statuses outside the repository for `raw`, `reduced`, and `reserve`. The protocols [C05R](protocol.json) and [C05S](split_protocol.json) define their respective fingerprints. A new run of these reference cases produces new logs, particularly due to timing. For a new measurement of C05S, create a new folder `split` adjacent to the three reference cases. The reader verifies the results without requiring the fingerprint of this fourth execution.

| Element C05S | SHA-256 hash of the measured run |
| --- | --- |
| `transient_day_4197_reserve.rs` | `017ea18436b250a375e378725311f41b500567d6aaa5004c2485174ca4449da1` |
| `support/day_profile.rs` | `d62c0454bbec46ca0db51d4c3b28819dc7f0b7c517676864822d44e9c848dd28` |
| Executable designated by line `Running` | `4efa4e51d8c8d8b2f519ea2a8c9edec3e495064b098f80fe033b0532f226c63b` |
| `split/proof.log` | `65c05824302c72197ac3d81b73501a9d22e6e92e9bd787fc32aac00da9172b3b` |
