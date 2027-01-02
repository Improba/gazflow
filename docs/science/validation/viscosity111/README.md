# Normal hydrogen viscosity at pipeline temperatures

The Rust property `gazflow_core::gas::transport::muzny_normal_hydrogen`
evaluates the [Muzny, Huber and Kazakov correlation](https://doi.org/10.1021/je301273j)
with its [2022 corrections](https://doi.org/10.1021/acs.jced.2c00523).
This opt-in property leaves the automatic selector, solver and serialized
study settings unchanged. [Frozen protocol and sources](protocol.md) ·
[Implementation](../../../../back/crates/gazflow-core/src/gas/transport/muzny.rs)

## Use and limits

```rust
use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::transport::muzny_normal_hydrogen;
use gazflow_core::units::{Pressure, Temperature};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let gas = Composition::pure(Component::Hydrogen);
    let temperature = Temperature::from_kelvin(298.15)?;
    let pressure = Pressure::from_pascals(5.0e6)?;
    let rho = Gerg2008.evaluate(pressure, temperature, &gas)?.values.density_kg_m3;
    let viscosity_pa_s = muzny_normal_hydrogen(temperature, rho, &gas)?;
    println!("{viscosity_pa_s} Pa·s");
    Ok(())
}
```

The function accepts 200 to 400 K and mass density greater than zero
and at most 25 kg/m³. Callers must ensure a consistent gas state within
the source pressure range and normal spin composition. The API has
no pressure or spin fraction argument. A trace of another component,
even within the composition sum tolerance, returns an error. For blends
the [lot 107 discrepancy](../viscosity107/README.md) remains open.

The original correlation spans the triple point to 1000 K at up to
200 MPa, with no critical enhancement. Its authors estimate 4% uncertainty
for supercritical fluid up to that pressure. Their 0.1% estimate for
200 to 400 K applies only up to 0.1 MPa, below every measurement here.
Neither estimate enters the agreement criterion.

## Formula checks

Equations 3 and 4 give the dilute viscosity. Equations 5 to 7 yield the
linear correction using molar density (molar mass 2.01588 g/mol), a virial
coefficient in m³/mol and inverse powers of T / 30.41 K. The conversion
uses the erratum's historical Avogadro constant 6.022137 × 10²³ mol⁻¹.
The higher orders in Eq. 9 use T / 33.145 K and mass density divided
by the corrected 90.909090909 kg/m³. The sum in µPa·s is converted to
Pa·s once at the API boundary.

All three published 40 K values pass the private formula check to the
printed precision. An additional public API unit check at 298.15 K and
10⁻⁸ kg/m³ compares with the paper's dilute limit of 8.8997 µPa·s.
The latter is a fitted constraint and only checks implementation and
units. The public function rejects cryogenic and zero-density inputs.

## Experimental comparison

At each measured pressure and temperature both viscosity models receive
the same direct GERG-2008 mass density. Agreement uses only the published
expanded measurement uncertainty U (k = 2). The absolute error is compared
with U before rounding. Each error is predicted minus measured.

- [Betken et al.](../viscosity107/protocol.md) provide 18 pure H₂ states
  from 298.15 to 348.17 K and 2.95840 to 18.4185 MPa. The candidate must
  also reject the 18 blend states.
- [Owuna et al.](https://doi.org/10.1007/s10765-024-03394-4) provide
  [12 additional states](owuna.csv) at 213.08 to 323.13 K and 1.19
  to 28.73 MPa. Section 2.5 reports a maximum of 22 MPa for H₂. We
  retain the individual Table 6 pressures, including four above 22 MPa.
  The apparatus uses a propane calibration. The authors also compare
  with Muzny, so their calculated column cannot serve as independent
  experimental evidence. Only the measured column is scored.

| Series | Model | Within U | Mean error (µPa·s) | Mean error (%) | Mean absolute relative error (%) |
|---|---|---:|---:|---:|---:|
| Betken | Lennard-Jones | 0/18 | −0.38043 | −4.010 | 4.010 |
| Betken | Muzny | 18/18 | −0.00565 | −0.059 | 0.164 |
| Owuna | Lennard-Jones | 8/12 | −0.30133 | −3.523 | 3.523 |
| Owuna | Muzny | 12/12 | +0.01687 | +0.214 | 0.320 |

Both series meet the frozen improvement criteria. Muzny reduces the
absolute error at every sampled state. The default misses all 18 Betken
states and four Owuna states (`t06-02`, `t06-07`, `t06-17`, `t06-30`).
The automatic selector still chooses Lennard-Jones at all 48 states,
including the 18 Betken blend states rejected by Muzny.
[Per-state predictions and residuals](results.json) use IDs from the
two input files. Each column below retains the sign at its own largest
absolute deviation.

| Series and model | Error (µPa·s) | Error (%) | Error / U | Reynolds number change (%) |
|---|---|---|---|---|
| Betken, Lennard-Jones | −0.50992 (`t10-14`) | −5.133 (`t10-14`) | −7.163 (`t10-01`) | +5.410 (`t10-14`) |
| Betken, Muzny | −0.07052 (`t10-11`) | −0.733 (`t10-11`) | −0.441 (`t10-11`) | +0.738 (`t10-11`) |
| Owuna, Lennard-Jones | −0.50699 (`t06-07`) | −5.414 (`t06-57`) | −1.878 (`t06-07`) | +5.724 (`t06-57`) |
| Owuna, Muzny | +0.12165 (`t06-39`) | +1.471 (`t06-39`) | +0.297 (`t06-39`) | −1.450 (`t06-39`) |

The Reynolds comparison holds mass flux and diameter fixed. For example,
at 273.42 K and 1.19 MPa, Muzny predicts 8.39165 µPa·s against
8.27 ± 0.41 µPa·s. Agreement within that uncertainty still permits a
1.450% shift in Reynolds number. A decision sensitive to a 1% change
would require closer examination. Neither study measures network friction
losses. The results support an optional pure-gas calculation at sampled
conditions. They do not establish uniform accuracy across the API range,
an automatic change of model, or a continuous transition to blends.
The extra evaluation runs only when requested. Its runtime relative to
the default has not been benchmarked.

## Replay

From `back/` in the project Docker environment, run the formula test and
the [integration test](../../../../back/crates/gazflow-core/tests/viscosity111.rs)
alongside the two baseline suites.

```bash
cargo test -p gazflow-core --lib gas::transport::muzny
cargo test -p gazflow-core --test viscosity111 --test gas_transport --test viscosity107 -- --nocapture
```

All eight tests passed. The integration test checks the two frozen CSV
hashes and emits the JSON record after `VISCOSITY111`. It distinguishes
invalid calculations from laboratory disagreement. A separate arithmetic
check using explicit power sums at the recorded densities reproduced all
30 Muzny predictions to within 10⁻¹² µPa·s. The 18 default predictions
also reproduce the [archived pure-gas control](../viscosity107/results.json)
within that tolerance. Recomputing residuals and summaries from the
measurements confirmed the classifications and extrema.
