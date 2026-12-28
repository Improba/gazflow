# Steady-state references for pandapipes 0.12.0

The four GasLib-11, 24, 40, and 135 networks are artificial networks published for testing purposes. The topology and naming XML files are read from the local corpus and controlled by exact fingerprints of [`gaslib-import.sha256`](../../../docs/testing/references/gaslib-import.sha256). Cite Schmidt et al., *GasLib: A Library of Gas Network Instances*, and Pfetsch et al., *Validation of nominations in gas network optimization*. GasLib data and derivatives are licensed under CC BY 3.0. [GasLib Catalog and Files](https://gaslib.zib.de/testData.html) · [Schmidt et al., 2017](https://doi.org/10.3390/data2040040) · [Pfetsch et al., §2](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=4) · [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)

## Common conditions and equations

- Normal volumes use the common density published at inlet conditions: 0.785 kg/m³ at 101 325 Pa and 273.15 K. The validation ideal gas thus uses `R = 101325 / (0,785 × 273,15) J/(kg·K)` at a temperature of 288.15 K and a constant viscosity of `1e-5 Pa·s`. [Reference state in Pfetsch et al., §2](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=4)
- Pipes retain their length, diameter, roughness, and orientation. Each network has a single elevation level, which the converter brings to zero. Pandapipes operates in relative pressure, and the adapter applies a reference atmosphere of 101 325 Pa for absolute conversion. The pipe law follows the `nikuradse` variant of version 0.12.0, with `λ = 64/Re + [2 log₁₀(D/k) + 1,14]⁻²` and one cell per pipe. Lossless connectors and local resistances `ζ` pass through the pandapipes valve component. The GasLib-11 valve is fixed open in both solvers. [pandapipes Documentation](https://pandapipes.readthedocs.io/en/v0.12.0/) · [Lohmeier et al., Appendix A](https://doi.org/10.3390/su12239899)
- Active component controls complete the published nominations for this synthetic reference calculation. The full model uses an absolute pressure ratio of 1.03 for a station without declared bypass, an ideal bypass if `internalBypassRequired="1"` (unit ratio), and a downstream setpoint of 35 bar absolute for the GasLib-24 regulator. This simplification neglects machine maps, their consumption, and terminal losses. Published nodal pressure limits remain controlled prior to reduction. The four cases validate the passive equations; active component feasibility study is scheduled for work package L5. [pandapipes Compressor Component](https://pandapipes.readthedocs.io/en/v0.12.0/components/compressor/compressor_component.html)
- The full model and the reduced model are solved separately using `tol_p = tol_m = tol_res = 1e-10`, up to 100 iterations, with no reuse of the initial point. After removing each `u → v`-oriented station or regulator, the reduced calculation enforces the oracle pressure at `v` and adds `−ṁᵤᵥ` to the injection at `u`. A reverse flow in the bypass becomes an injection at `u`. If `v` has a prescribed flow or if `u` already has a prescribed pressure, only one condition remains prescribed at the node. Initial flows, masked and computed, are recorded in `reduction.json`. Any balanced component, detached from anchoring by cuts, regains the oracle pressure from its first node by identifier. An unbalanced island is rejected.
- The converter ensures conservation of passive pressures and flows between the two pandapipes calculations. The harness then compares all nodes and all passive arcs to 0.1% relative, with an absolute floor of `1e-9 kg/s` for reference flows near zero. The comparisons use the versioned input and its SHA-256.

## Regeneration

Execute from the root of the repository. `GASLIB_DAT` denotes the public data folder retrieved with `scripts/fetch-import-corpus.sh`, defaulting to `back/dat/`.

```bash
docker build -t gazflow-lv-pandapipes:0.12.0 -f back/oracles/pandapipes/Dockerfile back/oracles
docker run --rm --network none --pull never --platform linux/amd64 \
  --user "$(id -u):$(id -g)" --entrypoint python \
  -v "${GASLIB_DAT:-$PWD/back/dat}:/gaslib:ro" \
  -v "$PWD/docs/testing/references/gaslib-import.sha256:/gaslib.sha256:ro" \
  -v "$PWD/docs/science/validation/cases:/cases" \
  gazflow-lv-pandapipes:0.12.0 /oracle/reduce_gaslib.py \
  --dat /gaslib --checksums /gaslib.sha256 --cases /cases --generated-on 2026-12-04 11 24 40 135
```

Once `case.json` is generated, the passive oracle regenerates automatically, without XML files, via `back/oracles/run.sh pandapipes <id> --generated-on 2026-12-04`.
