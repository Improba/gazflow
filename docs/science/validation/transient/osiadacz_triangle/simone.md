# GazFlow and SIMONE's curves on the triangle

On [the triangle inputs](reference-input.json), the two pressures deviate by at most 0.0583 bar from the values read in the article. The source flow differs by at most 0.787 Sm³/s. The inventory calculated by GazFlow is below at each date. The deviation reaches 1.13% of the SIMONE reading. The comparison is based on published plots, without access to the software installation. The V4 qualification remains partial.

The [GazFlow timing](../../benchmarks/d14-full-networks/bilan-20-decembre.md) covers only the main case. The median of 30.287 ms includes startup, initial calculation, and export. No comparable duration for SIMONE is established.

## Measurements

The [initial protocol](protocol.md) retains Papay and Colebrook-White on one cell per pipe and time steps of 180 s. The 49 time points include the steady-state start. The four flows are oriented according to the [data sheet](README.md). The maxima are absolute. The bias is the mean of GazFlow minus the SIMONE reading.

<!-- chiffres:triangle -->
| Quantity | Mean absolute error | Maximum | Bias | Within reading precision |
|---|---:|---:|---:|---:|
| Pressure at node 2 (bar) | 0.03121 | 0.05605 | −0.01034 | 5/49 |
| Pressure at node 3 (bar) | 0.03161 | 0.05826 | −0.01203 | 4/49 |
| Inlet flow (Sm³/s) | 0.21357 | 0.78668 | +0.02606 | 42/49 |
| Pipe 1 flow (Sm³/s) | 0.36787 | 0.55105 | +0.03553 | 13/49 |
| Pipe 2 flow (Sm³/s) | 0.38396 | 0.56632 | +0.00911 | 12/49 |
| Pipe 3 flow (Sm³/s) | 0.03191 | 0.08374 | −0.00798 | 49/49 |
| Linepack (million Sm³) | 0.04382 | 0.04648 | −0.04382 | 0/49 |
<!-- fin:triangle -->

The [initial report](comparison.json) includes ten configurations. With 20 pipe segments over 180 s, the maximum values are 0.0452 bar, 0.366 Sm³/s at the inlet, and 1.09% linepack. Changing the time step to 90 s results in only minor changes. At 180 s and a single mesh cell, a constant Darcy coefficient of 0.012 yields a pressure drop of 0.445 bar. Sensitivity to friction exceeds sensitivity to time step.

The initial linepack discrepancy amounts to approximately −43,860 Sm³. The largest variation in linepack since that initial time is about 3,300 Sm³. The [second report](sutton.json) reuses the ten tests by modifying only the pseudo-critical parameters. On the main mesh, the maximum linepack deviation drops to 0.24%, and the bias reverses sign. Thus, the discrepancy cannot be attributed solely to the time-stepping scheme. The twenty configurations have been executed twice on the `c13a0a3` solver with identical outputs. The ten outputs from the main series have also been reproduced to the octet level on `fe2a512`. The maximum mass defect remains below 0.002 g. It measures internal mass conservation, independent of the accuracy of the initial linepack.

## Method of reading and sensitivity analysis

[Pambour, Bolado-Lavin and Dijkema, §4.1 and Figures 6 to 8](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=14), DOI 10.1016/j.jngse.2015.11.036. The Groningen University PDF is not redistributed. The server reconstructs the cover and the PDF fingerprint may change. Record the files obtained during replay.

On page 684 of the journal, the SIMONE pressures are orange with dashed lines on both upper panels. The linepack is the dashed black line in the lower right panel. The endpoints of the vector segments are retained, without interpolation or realignment. The 49 time instants range from zero to 24 h in 30-minute steps. Each scale is verified against seven graduations. The flow rates on pages 684 and 685 are re-read on the four dashed plots and checked against the thirteen already digitized dates in the repository, for both curve authors. Values are rounded to 0.01 bar, 0.1 Sm³/s, and 0.001 million Sm³. The reading margins for pressures and flows reproduce the sheet. For linepack, 0.3 million Sm³ occupy approximately 372 pixels at 180 dpi. A value of 0.002 million Sm³ is retained, slightly more than two pixels. These margins quantify only the graphical reading. The point counts within these margins are not a qualification score.

The sensitivity variant was selected based on observation of the linepack bias. It retains all time steps, meshes, and both friction models. Only the two pseudo-critical constants change, without any numerical adjustment in SIMONE. [Sutton correlation, equations A-5 and A-6](https://blasingame.engr.tamu.edu/z_zCourse_Archive/P324_reference/P324_Course_Notes_%28pdf%29/P324_02A_Mod1_02_FluidProp.pdf#page=22). At relative density 0.6, it yields 676.904 psia and 352.26 °R, corresponding to approximately 4.667 MPa and 195.70 K. It illustrates the dependence on the gas model. It does not allow recovery of the actual composition or settings used by SIMONE.

## Reproduction

The [Rust program](../../../../../back/crates/gazflow-core/examples/simone_triangle.rs) receives only the input sheet. Starting from the repository root, keep the PDF outside the repository. Use Python 3.12 and PyMuPDF 2.1. The sensitivity profile is generated separately without rewriting the source file. Define `PDF` with the path to the academic document and apply the shared quota to the container according to the [procedure D14](../../benchmarks/d14-full-networks/README.md).

```bash
set -eu
D=docs/science/validation/transient/osiadacz_triangle
out=$(mktemp -d)
src=back/crates/gazflow-core/examples/simone_triangle.rs
python3 -B -m unittest discover -s "$D" -p test_compare_triangle.py
python3 -B "$D/sensitivity.py" "$src" > "$out/sutton.rs"
for arm in simone_triangle sutton
do
  mount=()
  if test "$arm" = sutton; then
    mount=(-v "$out/sutton.rs:/app/$src:ro")
  fi
  docker compose run --rm --no-deps -T -e RAYON_NUM_THREADS=1 -e CARGO_BUILD_JOBS=2     "${mount[@]}" back bash -ec '
      cargo test --locked --release -p gazflow-core --example simone_triangle >&2
      cargo build --locked --release -p gazflow-core --example simone_triangle >&2
      target/release/examples/simone_triangle "$1"' replay "/app/$D/reference-input.json" > "$out/$arm.jsonl"
  python3 -B "$D/compare_triangle.py" "$D" "$PDF" "$out/$arm.jsonl" > "$out/$arm.json"
done
```

The PDF may change its fingerprint upon download. The reader requires identification of the seven series and consistency of flow rates with previously published readings in the repository. No external graphics are redistributed. The runtime of SIMONE is not published for this case.
