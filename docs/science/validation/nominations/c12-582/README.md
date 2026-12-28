# C12 · Active transport on GasLib-582

The [protocol](protocol.json) was frozen prior to the test. Its SHA-256 fingerprint is `184e4b4b8d2a22c09217c03c8e3d37059722add9d69deb60a1eccd3e0c12898f`. The benchmark distinguishes the published service, the added assumptions, and the replay verdict. The comparison criterion focuses on two steady-state states with the same delivered service and comparable total inventory.

## Three distinct questions

1. **Reference C07.** Retrieve the [verified point on nomination cold_3104](../c07/README.md#verified-point-on-gaslib-582) at 100%, with unchanged study commands. The published decisions `dG_1=d1` and `dG_2=d1_3` are selected. The five stations are shut down. The control awaits 381,40867278 kg/s delivered and 7 871 006.23 Pa absolute at `sink_122`. The failures C07 on `mild_618`, `cold_13`, and `warm_95_2051` remain separately documented.
2. **Public request with compression.** Maintain the flow rates from the nomination. Set the regulator 21 outlet to 48 bar absolute and request 64 kg/s at station 5 aspiration. Active regimes accept that source 28 compensates fuel beyond its nomination. These commands and the fuel agreement are study assumptions. Even in case of success, the nomination with strictly fixed anchoring flow remains a separate issue.
3. **Added transfer.** Close regulator 21. The zero flows of `source_26` and `sink_128` become respectively +64 and −64 kg/s, resulting in a total expected delivery of 445,40867278 kg/s. No other suction changes. The transfer requires passage through station 5. Both variants A and B use turbocompressor `compressor_1`, configuration `config_2`, and ambient temperature of 288.15 K. Variant A fixes the aspiration at 48 bar absolute, while variant B sets it at 49 bar absolute. These two cases are synthetic on the public network.

The piston machine `config_1` declares a null maximum torque in its catalog. The benchmark does not invent capacity and does not use this machine for comparison. The configuration choice and setpoints remain imposed. No cost or optimum is inferred from power values.

## Replay and comparison

The program checks the fingerprints of the files, imports the 582 nodes and 609 arcs, and restarts the commands and initial levels of the zones with zero flow from C07. The solution candidate is applied to the 568 nodes and 586 arcs in service using the 278 pipes. The NoVa verifier reconstructs the components from the entire network and performs the calculation using GERG-2008 direct, Gaz H, 288.15 K, and Colebrook-White. The six zero-flow islands outside service re-establish analytical balance at 5 MPa from C07. They contain no pipe with linepack. The calculation of nominal masses uses the normal density published by 0.82 kg/m³.

The [Python check](audit.py) starts from XML files by reusing the independent readers from C07. It examines the 160 boundaries, CDF directions, nominal pressures, node and pipe limits, even closed ports, node balances, station flows, and fuel draw. The outlet flow equals the inlet flow minus the fuel drawn at suction. An active station must increase pressure with positive height, flow, and power, without violating envelope constraints. The NoVa thresholds remain at 1 Pa, 10⁻⁶ kg/s, and 10⁻⁶ in relative terms. The check does not recompute the mass conservation law or thermodynamic properties.

For a pipe, the linepack is the cross-sectional area multiplied by the length and the cell-specific density computed by the solver. The steady-state discretization uses one cell per pipe. The sum of the 278 linepacks is recalculated from the XML dimensions. The absolute difference between A and B must remain less than or equal to 1 kg. To balance the linepacks, B adjusts the source pressure 28 using the secant method between 83.6 and 84.2 bar absolute, starting at 83.9 bar and then at 83.8 bar. The budget allows up to six trials. A violation or failure is not considered proof of impossibility.

The equality of the total steady-state linepack does not guarantee identical spatial distribution. This benchmark does not measure the initial and final daily linepacks, nor the energy cost of transition, nor the upstream effect of a different supply pressure. Daily savings would require a transient replay from a common state, with identical commitments and a controlled terminal balance. The [synthetic low-flow day](../../../../../back/crates/gazflow-io/tests/transient_day_582.rs) uses distinct commands and demand profiles.

## Reproduction and origin

The GasLib v2 files from November 29, 2021, originate from the team [GasLib](https://gaslib.zib.de/data.html). See [GasLib, a Library of Gas Network Instances](https://doi.org/10.3390/data2040040), Pfetsch et al., [Validation of Nominations in Gas Network Optimization](https://opus4.kobv.de/opus4-zib/files/1653/ZR-12-41_revised.pdf) and the license [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). The protocol identifies the four files and the C07 commands by fingerprint. The XML files are not redistributed here.

With the data in `back/dat`, set up an injectable results directory on `/evidence` and launch it from within the container starting at `back`

```sh
cargo run --locked --release -p gazflow-io --example c12_active_582 > /evidence/c12-582.jsonl
```

From the root of the repository, replace the journal path with its host location

```sh
lot=docs/science/validation/nominations/c12-582
python3 -B -m unittest discover -s "$lot" -p test_audit.py
python3 -B "$lot/audit.py" /evidence/c12-582.jsonl back/dat
```

The raw output retains rejections. The audit exit code is zero only if a reference and a comparable pair have been found. The public demand with compression has its own verdict. The total runtime includes import, computation, Rust checks, and journal generation. The peak memory `VmHWM` of this Linux process is reported in KiB. Compilation and independent Python checks are excluded.

## Results as of December 17, 2026

The [six calculated points](results.json) passed the NoVa replay and independent XML validation. For public demands, the turbocompressor draws 64 kg/s, compresses from 47.945 to 81.034 bar absolute, and returns 63.581330 kg/s. Source 28 supplies 239.129781 kg/s instead of 238.711111 kg/s to exactly compensate for fuel. The steady-state inventory is 91,904.177 kg lower than that of the C07 stopped point. This difference prevents comparing these two powers as equivalent plan powers.

| Point | Delivery, kg/s | Anchor, Pa absolute | Inventory, kg | Shaft, MW | Fuel, kg/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| C07 stopped | 381.408673 | 8 390 000 | 34 499 833.740 | 0 | 0 |
| Public demand and appointment | 381.408673 | 8 390 000 | 34 407 929.563 | 5.481592 | 0.418670 |
| A | 445.408673 | 8 390 000 | 34 397 001.124 | 5.431601 | 0.415717 |
| B, first attempt | 445.408673 | 8 390 000 | 34 405 364.840 | 5.198758 | 0.401963 |
| B, second attempt | 445.408673 | 8 380 000 | 34 387 424.314 | 5.185300 | 0.401168 |
| B, third attempt | 445.408673 | 8 385 338.088 | 34 397 000.632 | 5.192486 | 0.401593 |

The first two anchor pressures of B yield inventory differences of +8,363.716 and −9,576.810 kg. The third attempt of B satisfies the criterion at −0.492 kg. Its shaft power is 239.115 kW lower than that of A, with different inlet pressures. The energy required upstream to achieve these pressures remains unknown.

Each point contains 5 474 margins NoVa. The smallest margin at the nominal pressure boundaries of the six points is +31 325 Pa at source 28. The largest recalculated nodal imbalance is 5.69 × 10⁻¹⁴ kg/s. The three undefined circulations of the short connections 61, 71, and 73 are set to zero and flagged. The independent guard rejects copies of A the six pressure, fuel, machine speed, flow rate, delivery, and inventory alterations. Five unit tests also control the negative reference cases and the progression of tests B.

A first run of the benchmark recovered C07 before failing during active command preparation. The discrete choice had already replaced the control model with a shutdown. The command for station 5 is now explicitly constructed with frozen parameters. The complete execution in optimized profile took 0.925 s, reaching a maximum resident of 12,896 Kio in the process. This single measurement on four authorized processors does not establish a delay guarantee.
