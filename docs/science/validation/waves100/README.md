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
