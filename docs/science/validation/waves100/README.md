# Matched work for the implicit wave stage

## Protocol fixed before replay

In the lossless, horizontal, isothermal ideal-gas limit without convection,
each characteristic travels at ±c. For a spatial box and a trapezoidal
time step the right-going Fourier multiplier is

    z = C tan(k dx/2),  G = (1 - i z)/(1 + i z),  C = c dt/dx.

The modulus is one. At C = 1 this is the exact one-cell translation.
Near that point the phase lag per step starts at
C (C² - 1) (k dx)³ / 12 for resolved modes. This predicts reduced
smearing at matched stage count, **not** absence of ringing. The
undamped stiff limit and dispersive short waves make a blanket change
unsafe. The strict inverse Courant check excludes equality. Keep it.

Replay all 24 [generated networks](../generated78/README.md) and two
new graphs in [transfer.jsonl](transfer.jsonl), one asymmetric fork
and one cross-linked loop with a short reach and opposing ramps.
Use the same 24.5 m cap in all arms, just below the 25 m travelled in
1/16 s at 400 m/s, so each integral multiple of 25 m gains a cell
on these networks. Start at rest, 30 bar absolute. Hold relative
Newton tolerance at 1e-8. Compare on the common 8 Hz clock over 10 s.

* TR-BDF2 at 1/8 s, 160 stages.
* Only the existing implicit trapezoidal stage at 1/16 s, 160 stages.
* The same trapezoidal stage at 1/8 s, 80 stages, to isolate loss of
  phase accuracy away from a Courant number of one.

Use the independent characteristic delays of [69](../holdout69/loop.py).
Retain the per-signal 5% and 1 g inventory screens, maximum excess,
absolute pressure and flow errors, step and cumulative mass defects
(1e-7 kg) and count numerical factorizations. A smaller peak error alone
does not qualify a method. For the [known pressure dip](../impact98.md)
report the interval of low-pressure settings with different decisions.
Also count increases in maximum absolute pressure error by network.
Require improvements on both unseen graphs before calling the effect
transferable, and all screens before considering broader qualification.
No stage-only experiment may generate a stamped TR-BDF2 solution or
enter the adaptive controller.

## Results

The 16 Hz stage reduces maximum pressure and port flow errors on each
of the 24 original graphs and both new graphs. **It still fails on
21 original graphs and both new ones.** At half that frequency it
increases both errors on every graph. Damping and phase must be
considered together. Keep the existing integrator.

Each entry below is a maximum over the sampled times and locations
of one graph, then the median or maximum over the 24 original graphs.
The common cap differs from the original 25 m in 78. Compare arms
within this experiment. Each trajectory needed one numeric factorization.
Stage count and factorization count do not measure elapsed time.

| Method | Pressure median / max (Pa) | Port flow median / max (kg/s) | Max inventory error (g) | Max excess / excursion | Failed signals / 534 | Failed inventories / 24 | All checks passed / 24 |
|---|---:|---:|---:|---:|---:|---:|---:|
| TR-BDF2, 8 Hz | 299 / 1,138 | 0.233 / 0.600 | 87.14 | 13.83% | 378 | 24 | 0 |
| TR, 16 Hz | 130 / 587 | 0.107 / 0.315 | 15.27 | 7.33% | 275 | 19 | 3 |
| TR, 8 Hz | 578 / 2,672 | 0.523 / 1.468 | 193.67 | 39.02% | 495 | 24 | 0 |

All 78 runs pass the discrete mass checks. The inventory error above
compares with integrated supply from the analytical wave history.
Even exact balance of numerical boundary flows cannot guarantee that
those flows are physically accurate.

| New graph | Method | Max pressure error (Pa) | Max port error (kg/s) | Max inventory error (g) | Failed signals |
|---|---|---:|---:|---:|---:|
| Fork | TR-BDF2, 8 Hz | 877 | 0.356 | 60.94 | 7/7 |
| Fork | TR, 16 Hz | 324 | 0.165 | 11.12 | 0/7 |
| Fork | TR, 8 Hz | 1,274 | 0.725 | 153.79 | 7/7 |
| Bridge | TR-BDF2, 8 Hz | 690 | 0.285 | 59.38 | 15/15 |
| Bridge | TR, 16 Hz | 409 | 0.153 | 12.73 | 8/15 |
| Bridge | TR, 8 Hz | 1,756 | 0.747 | 162.66 | 15/15 |

### Pressure decision

At n4 on `tree-0-pulse` the reference minimum at 7 s is 29.95247 bar
absolute. TR-BDF2 gives 29.96385 bar and TR at 16 Hz gives 29.95779 bar,
both at 7 s. A low-pressure setting strictly between reference and
prediction would miss a sampled crossing. That interval narrows from
11.38 to 5.32 mbar, still 11% of the 47.53 mbar reference excursion.
At 8 Hz TR reaches its minimum at 7.125 s and misses by 16.32 mbar.
No operating margin or sub-sample extremum is known.

### Reproduce

From `back/` in Docker, run the [stage experiment](../../../../back/crates/gazflow-core/src/transient/study/tests/waves.rs)
and [score the resulting log](compare.py).

```sh
cargo test --locked --profile validation -p gazflow-core --lib matched_wave_stages -- --ignored --nocapture > /tmp/waves.log
python3 -B ../docs/science/validation/waves100/compare.py /tmp/waves.log
```

The Rust test verifies the grid and balances. The Python check requires
complete traces, checks port balances and returns nonzero for the
retained 16 Hz accuracy failures. The 8 Hz arm changes both the stage
count and the Courant number. It tests sensitivity without isolating
the causes. No method is selected by graph name or geometry.
