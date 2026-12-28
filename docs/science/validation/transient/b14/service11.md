# Three service days on GasLib-11

The local file `service11.b14` carries version `gazflow-active-day/v3`. It preserves the demands from the [initial day](journee.md) of 11 and the commands from the [service case](../../stations/service.md) at nominal level. The set v1 and the [calibration set v2](calibrage.md) remain unchanged. The new version contains exclusively the three variants of 11 on revision `623edf83c276a9aa04fa30afc0c5e5d9ff8516fa5665d49e41a039f1d940ddb7`. The commands are synthetic. The file contains neither the network nor the calculation results.

The [step and mesh refinement](maillage11.md) controls the three days at six resolutions, including margins and inventory variations.

## Setpoints and proofs of the benchmark engine

With s = sin(2πt / 86 400), the hourly prescribed withdrawals are 30.675 f, 52.499 f and 52.499 f kg/s. The imposed injections at `entry02` and `entry03` are 23.288 and 87.373 kg/s. All other variables from the [acceptance test B14](journee.md), including network and map limits, are preserved. All hourly values are linearly interpolated. The speeds below are expressed in tr/min, pressures in absolute bar. CS02 operates in configuration 1, as does CS01 in service.

| Variant | f | Pressure at entry01 | CS01 | CS02 |
|---|---|---:|---|---|
| `nominal` | 1 + 0.01 s | 60 | 4 100 | 5 500 |
| `peak` | 1 + 0.01 s + 0.02 max(0, s) | 60 f | 4 100 | 5 500 × [1 + 0.5 max(0, f − 1)] |
| `outage` | 1 + 0.01 s | 69.25 f | Forced branching | 5 500 |

All studies use TR-BDF2 with a prescribed time step capped at 300 s, maximum mesh size of 2 km, relative resolution tolerances of 10⁻¹⁰ and continuity tolerances of 10⁻¹². The signed balance is limited to 10⁻⁷ kg. The nominal corresponds to the precision option of 11 on v1. Support for [pressure](pointe11.md) during unavailability and support for [velocity](pointe11-bis.md) during peak demand are new controls.

| Benchmark case | Accepted steps | Signed balance, kg | Observation |
|---|---:|---:|---|
| Nominal, enhanced precision | 288 | +5.34024 × 10⁻⁸ | Nominal control settings for operation |
| Peak with both supports | 288 | +6.97336 × 10⁻¹⁰ | Minimum of 11 110.60 Pa above the threshold at exits 02 and 03 at 7 h |
| CS01 in branching with pressure support | 288 | +1.61440 × 10⁻¹¹ | Minimum of 5 750 Pa below the ceiling of entry01 at 6 h |

The two re-runs of the benchmark for the peak load are identical to each other, as are the cases for unavailability. Readings with the `check_active_day.reasons` criteria show no rejection on these variants. At peak, the minimal pressure margin at `entry02` is 18 864.81 Pa, the minimal low-pressure margin at N04 is 61 832.80 Pa, and the pumping margin at CS02 is 522.10 J/kg. The low-pressure margin at both exits during unavailability is 84 535.52 Pa. The pipe returns a total of 683.45 kg at peak and 2 834.71 kg during unavailability. These end-of-day results do not allow concluding to identical linepack savings.

These observations neither qualify the initially rejected variants nor the peak case with only pressure support. No reserve for a higher demand or measurement error is demonstrated. The following HTTP tests separately verify passage through the server.

## File and calculation request

The [export test](../../../../../back/crates/gazflow-io/tests/support/pointe11.rs) adopts the structure of studies v2 with `schema_version`, `duration_s` and `studies` at the root. The three studies are identified by `11-service-nominal`, `11-service-peak` and `11-service-outage`. Each study provides `size`, `network_sha256`, `variant`, `candidate_id`, `description`, `active`, `conditions`, `model` and `boundary_profiles`. Each of the three outputs and the anchoring pressure has exactly 25 points, even though the pressure is constant.

The only peak adds `boundary_profiles.station_speed_per_s.CS02_N04_N05` with `interpolation` equal to `linear` and 25 `points` of fields `time_s` and `value`. The values are revolutions per second, without display rounding. The machine is `T_CS2_M4_2`, already declared in the initial setpoint. The server retains the other commands and auxiliary elements. It requires a startup profile starting at the initial speed of an open station in service, remaining within the machine bounds, with strictly increasing time instants starting from zero. It maintains the last speed. A scheduled or conditional event on this same station triggers a rejection. An absent or empty field does not alter the historical serialization of profiles. The contract is defined in [OpenAPI v2](../../../../contracts/openapi-v2.yaml).

After comparing the network fingerprint against that read from `GET /api/v2/networks/GasLib-11`, send to `POST /api/v2/simulate/transient` only the model fields of the study where `network_id` equals `GasLib-11`, `delivery` equals `batch`, `duration_s` equals 86 400, `initial.method` equals `steady`, and `initial.conditions` and `boundary_profiles` are copied from this study. The server reads a calculation request. The file `.b14` is a client-side preparation support. Older browser versions that only validate v1 and v2 do not recognize v3. Omitting the ramp or replacing it with jumps would result in a different study.

## Reproduction

In the limited backend container, with the import corpus and an empty output directory mounted on `/evidence`, execute commands from `/app/back`. The export test refuses to overwrite an existing file.

```sh
cargo test --locked --release -p gazflow-study --lib schedule::tests:: -- --test-threads=1
GAZFLOW_B14_SERVICE11_OUTPUT=/evidence/service11.b14 cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::speed_support::export_service_days -- --exact --nocapture
GAZFLOW_B14_SERVICE11_FILE=/evidence/service11.b14 cargo test --locked --release -p gazflow-server --test api_v2 service11::replay_service_days -- --ignored --exact --nocapture --test-threads=1
```

Regenerate into a new file and compare the byte sizes. Execute the [HTTP test](../../../../../back/crates/gazflow-server/tests/api_v2/service11.rs) twice from cold start, preserve the status codes, and compare the three lines `B14-SERVICE-HTTP` from each stderr log. The request passes through the in-memory HTTP router without opening any port. A counter-test imposes a concurrent event on CS02. Controls are performed on balance, duration, mass balance, published nodal pressures, station operating modes and margins, and on the CS02 speed tracking, maintained to within 10⁻⁶ revolutions per second at each accepted step. Internal mesh and fuel controls remain those of benchmark B14. The test also requires that the constant nominal pressure preserves the computational fingerprint of the same study without this profile, and that removing the peak ramp alters this fingerprint.

The file fingerprint signs the input bytes. The server condition fingerprint also covers the developed schedule, initial state, duration, gas model, and mesh. The HTTP step fingerprint signs the published observations. None of these three fingerprints should be confused with those of the internal states of the engine benchmark.

## Results on the router

The benchmark produced the same file in both compilation profiles. Its SHA-256 fingerprint is `ece6218a420d164acaf025060afb0b9894f64961a3cc57b76d4084f8b65a76b9`. Two independent runs of the optimized HTTP test produce the same time step fingerprints and the same measurements.

| Variant | Accepted steps | Minimum node pressure margin, Pa | Cumulative deficit, kg |
|---|---:|---:|---:|
| Nominal | 288 | 13 951.86 | +5.3402 × 10⁻⁸ |
| Peak | 288 | 11 110.60 | +6.9734 × 10⁻¹⁰ |
| Unavailability | 288 | 5 750.00 | +1.6144 × 10⁻¹¹ |

The peak and unavailability draw from the network linepack. The success of these three separate days neither validates their sequence nor the rejected days from the initial or calibration sets. Control here is performed on the in-memory router. The recovery of archives and access rights on another installation are subject to a separate test.

## Recovery on a second test installation

The [browser campaign](../../../../../scripts/test-b14-browser.cjs) writes the three ZIP files and reports into a blank folder indicated by `GAZFLOW_B14_ARCHIVES`. Keep its log in `F1_LOG`. Use the v3 instructions file from this page and verify locally.

```bash
export GAZFLOW_B14_FILE="$PROOFS/service11.b14"
python3 -B -m unittest discover -s scripts/service11 -v
node scripts/service11/test-vitesse.cjs
python3 -B scripts/service11/archives11.py "$GAZFLOW_B14_FILE" "$F1_LOG" "$GAZFLOW_B14_ARCHIVES"
```

The [reader](../../../../../scripts/service11/archives11.py) provides the three fingerprints of the ZIP files and their variants. For each input, supply to the [protected path](../../../../../scripts/test-b14-return-browser.cjs) `GAZFLOW_B14_RETURN_ZIP` and `GAZFLOW_B14_RETURN_VARIANT`, as well as `GAZFLOW_SERVICE11_BROWSER_LOG` for the original journal, `GAZFLOW_SERVICE11_B14_V1` and `GAZFLOW_SERVICE11_B14_V2` for the intact historical files. Keep the original exports alongside the ZIP files. Historical profiles are tested before matching the correct file.

On the pilot copy of the service, the three variants are cold-started. The control compares 288 speeds per variant. It checks the peak ramp and the two constant speeds. The other two files are rejected for each of the three variants, as well as a truncated archive and a duration modification. The two roles without rights launch no replay. This automated control differs from an engineer-led restart.
