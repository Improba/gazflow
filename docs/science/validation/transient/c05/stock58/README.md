# GasLib-4197: restore the inventory to 24 hours by setting source pressure to 11.

This digital control benchmark seeks a setpoint for each pair of nomination and storage law, at a maximum time step of 300 s. The flow commands and withdrawals remain unchanged. The only modification is the source pressure at 11 set to 24 hours. The [bench control](../../../../../../back/crates/gazflow-io/examples/echelle40/pilotage42.rs) linearly interpolates this value from the 23-hour value.

## Fixed-command reference cases

The historical counter-test uses the [16 days of relaxation57](../relaxation57/corrige.json). Inventory deviations at 300 s are −2.29 and −1,161.29 kg out of 2476, and −4.76 and −1,322.31 kg out of 1590, in isothermal then relaxation phases. All four mass balances are correct. All four restorations fail. Between 300 and 37.5 s, the final inventory of the 1590 isothermal case varies by more than 23 kg under fixed setpoints. A setpoint adjusted at 300 s must therefore be requalified if the time step changes.

The [offline control](verifier.py) checks the fingerprints of the 16 historical traces and re-examines the four days at 300 s. Each calibration campaign requires its own **fixed-control reference cases**, executed with the same binary, the same threads, and the same [reference inputs](../relaxation57/entrees.json). The scripts also verify the initial state identity, including density values. Observations up to 23 h inclusive must all match those of the pair reference case, including any additional instrument fields.

## Tests at 300 s

The [first test](reglage.py) estimates the gain in kg/Pa from the rounded deviations of +6 931 and +5 245 kg published by [isolement55](../isolement55/README.md) and the final pressure difference between the programs before and after correction. This estimate provides only the first pressure displacement, equal to the negative of the new reference case's linepack defect divided by the gain. If the result remains outside the target, the [pilot](piloter.py) recalculates the slope over the last two days using the secant method. It rejects a zero or negative slope and maintains an ascending ramp between the 23 h setpoint and the initial pressure. The calculation stops after at most four proposals, upon the first rejection or bound violation, or as soon as the target is reached.

Each proposal is written before simulation and replayed over 86 400 s starting from the controlled initial state. No restart at 23 h or command modification occurs during the calculation. The results are used for tuning, without constituting an independent validation of the control on another grid or another day.

The relaxation controls [relaxation57](../relaxation57/README.md) preserve 23 284 initial bounds, 100 728 hourly pressures, five flow meters at each step, and the solver's signals on other limits at the end of each step. The source pressure 11 must also reproduce the 24 setpoints. The accumulated defect recalculated must remain at most 10⁻⁷ kg at each step. The restitution requires an absolute error strictly below 1 kg. The replay duration must be strictly below 300 s to satisfy all criteria. Each duration excludes previous tests. A deviation between two observations and the actual source availability remain open.

## Results as of December 27, 2026

The [four settings](resultats.json) satisfy the three criteria. The [campaign binary](../convergence58/README.md) uses the `5a9a71d8` kernel and native compilation on Intel Core Ultra 7 155H. The maximum time step is 300 s. Each duration covers a full day. The references have run in pairs. The tuning tests have run individually, each using the same share of two CPU cores. Their duration difference therefore does not reflect the effect of the setpoint.

| Case | Reference case inventory (kg) | Setpoint variation relative to reference case (Pa) | Tests | Final inventory minus initial inventory (kg) | Reference case(s) | Last trial (s) |
|---|---:|---:|---:|---:|---:|---:|
| 2476 isothermal case | −2.283 | +1.764 | 1 | +0.015006 | 296.52 | 236.67 |
| 2476 relaxation case | −1 161.293 | +910.476 | 2 | −0.016354 | 293.94 | 227.11 |
| 1590 isothermal case | −4.757 | +3.614 | 1 | +0.024645 | 290.46 | 224.13 |
| 1590 relaxation case | −1 322.312 | +1 020.687 | 2 | −0.022999 | 279.90 | 223.43 |

The reference case inventory is also expressed as variation from the start. The first relaxation trials left −16.495 and −20.771 kg. The six tuning trials retain the reference case fingerprint up to 23 h inclusive, and the accumulated defect maximum remains below 1.07 × 10⁻⁸ kg. The six tuning simulations represent a total of approximately 23 minutes, excluding reference cases and controls. The 300 s target applies to replaying a setpoint. Tuning is specific to each law and this mesh. A numerical precision at the gram level over some 33 million kg does not provide the precision of an operational inventory measurement.

To obtain the four programs without recomputation, execute `python3 -B programmes.py /out/programmes` from this directory. The [generator](programmes.py) verifies that each file has exactly the fingerprint used by the engine. The rounded values in the table are not used to reconstruct the programs.

## Reproduce

Restart the [relaxation preparation57](../relaxation57/README.md#reproduce-both-campaigns) in the backend container, with the same CPU budget. The instrumented binary selected for the campaign is designated by `$b`. Load the 16 historical traces of the corrected engine under `/historique`, the initial guesses under `/out/isole`, and the corpus under `/archive` and `dat` in read-only mode. Use a new output for each binary.

```bash
cd /app/back
d=/app/docs/science/validation/transient/c05
python3 -B "$d/stock58/test_stock.py"
mkdir -p /out/stock
python3 -B "$d/relaxation57/rejouer.py" "$b" /archive /out/isole /out/stock/temoins --grids 1
for n in 2476 1590
do
  for law in isothermal thermal_relaxation
  do
    python3 -B "$d/stock58/piloter.py" "$b" /archive /out/isole /out/stock --code "$n" --law "$law"
  done
done
python3 -B "$d/stock58/verifier.py" /archive /out/isole /historique /out/stock > /out/stock58.json
```

The [optional preparer](preparer.py) performs `/out/stock` after creating reference cases and allows viewing the first four proposals. The pilot accepts a restart with the same inputs and retains the rejections. Its exit code 0 indicates a restitution within bounds with a conforming balance, regardless of duration. The offline verifier includes duration in its verdict and prints the report in case this criterion fails. By omitting the last directory, it verifies only the historical counter-test. No raw GasLib data shall be versioned.
