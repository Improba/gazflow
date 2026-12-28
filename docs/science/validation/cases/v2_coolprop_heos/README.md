# Gas property reconciliation with CoolProp HEOS

The [case](case.json) describes 27 pressure-temperature states for methane, hydrogen, and a synthetic mixture. The matrix compares seven declared properties against two independent references. The two versioned outputs contain the SHA-256 of the same input file.

- The [NIST GERG-2008 reference](nist-gerg2008.json) validates the Rust kernel with a relative threshold of 10⁻⁶ from lot L2. It originates from the NIST C++ code at revision `3bdb9ab8ff317c618b0b59d1b704c2c86ddc5fce`. The 189 kernel values satisfy the threshold. The maximum relative deviation measured is 1.90 × 10⁻¹⁵.
- The [CoolProp HEOS reconciliation](oracle.json) preserves the descriptive threshold of 0.1% set in the initial case. It publishes the observed value, the HEOS value, the deviation, and the threshold for each of the 189 comparisons. CoolProp also provides viscosity values for pure substances. The viscosity calculation has its [dedicated validation](../viscosity-owuna/README.md).

The two oracles agree to 0.1% on 179 out of 189 comparisons. The ten largest discrepancies concern the Joule-Thomson coefficient, nine for hydrogen and one for methane. The largest relative error is 6.23% for hydrogen at 100,000 Pa and 275 K. HEOS gives −0.251584 K/MPa and GERG-2008 from NIST gives −0.235905 K/MPa, a difference of 0.015680 K/MPa. The comparison between oracles reproduces this discrepancy independently of the Rust solver. The [qualification grid at 294 states](../gerg-nist-grid/README.md) also covers hydrogen and boron gases and hydrogen mixtures.

## Reproduction

From the root of the deposit, with the NIST C++ code in `NIST/AGA8CODE/C`:

```sh
c++ -O2 -std=c++17 -I NIST/AGA8CODE/C back/oracles/nist-gerg/probe.cpp NIST/AGA8CODE/C/GERG2008.cpp -o /tmp/nist-gerg
python3 back/oracles/nist-gerg/generate.py /tmp/nist-gerg docs/science/validation/cases/v2_coolprop_heos/case.json --date 2026-12-05
back/oracles/run.sh coolprop v2_coolprop_heos --generated-on 2026-12-04
./scripts/validation.sh validation
```
