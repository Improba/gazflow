> English translation. [Original evidence file](conditional.md) preserved verbatim.

# Exploratory counter-test with complete initial state

Protocol fixed after the Yamal D02 decision and before reading the GazFlow replay. The same targets have already been used to record the protected test. This counter-test does not make them novel.

Use exclusively the finest grid planned in the [replay protocol](../../transient/yamal/protocole.md), 242 cells, 5 s. Verify references, order, completeness, step size, and conservation. The complete initial profile of the reference simulator is provided to GazFlow, including the six values to be masked subsequently. The boundary program is known. Do not use any other reference snapshot, nor correct the clock. Observations are those from the protected test, including noise, bias, gaps, and calculated alarms, all derived by the same method. Compare against the 56 common dates starting from the second date. No updates from future estimates, no carry-over of corrections to the next calculation.

In each section x, relative abscissa, linearize the Darcy pressure drop around the dynamic forecast G, using the same four flow modes B and the same constant K as in the protected test.

    δq(x) = B(x) δb
    δp(x) = [pG(0) δp(0) − K ∫₀ˣ qG(u) B(u) du δb] / pG(x)

The integral uses trapezoidal rules at 122 points exported by GazFlow. The corrections neglect inertia, which remains in the forecast. Use a priori diagonal centered at zero, 10 kPa for δp(0) and 2 kg/s per flow coefficient. These scales adopt the benchmark restart reference limits as a hypothesis. The measurement standard deviations remain those of the injected noise, 250 Pa and 0.12 kg/s. No adjustment.

Compare the raw forecast, an update using only the three flow rates, then an update using flows and valid pressures. Solve the weighted least squares problem with the prior. Report mean absolute error, maximum error and nominal 95 % coverage using covariance propagation. Retain both protected estimators as benchmarks. Each ramp groups the three observations whose preceding 1 440 s interval strictly overlaps its duration, with the rise from 6 to 7 h and the fall from 15 to 16 h. Times immediately after the rise are therefore included through 7 h 12. To attribute an improvement to pressure data, require a strict reduction in mean error across the three flows on each ramp relative to both the raw forecast and the flow-only correction. Track the D02 limits of 5 000 Pa and 0.5 kg/s and the 90 % coverage criterion across the 56 times separately. No result supersedes the verdict of the protected experiment.
