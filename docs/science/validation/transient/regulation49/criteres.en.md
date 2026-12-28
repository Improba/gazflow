> English translation. [Original evidence file](criteres.md) preserved verbatim.

# R05, measurement and recovery delay

Protocol dated December 22, 2026, established prior to the new calculations. The [contacts without recovery](../regulation46/README.md) and the [first sixteen seconds without delay](../regulation47/README.md) are known.

Keep parameters A and B from the [benchmark](../regulation42/criteres.en.md). The regulator continuously receives the exact tank pressure with a constant delay m. It applies each order upon reception. Independently, the drawdown immediately returns to 3 kg/s at the prescribed date plus b. The two delays are parallel. They do not add.

* Test m = b from 0 to 400 ms in steps of 50 ms, then 450 ms. Isolate each delay at 200 and 400 ms with the other set to zero. Retain both scenarios, including rejections. Do not assume monotonicity in delay.
* Evaluate service at 16, 20, and then 24 seconds. Verify the inventory margin between nodes, port boundaries, critical operating regimes, and travel times. Provide the due mass with the peak supplement and the possible arrival of the second opening. If delivery is impossible, identify the first constraint and do not credit any mass. Distinguish between a proven impossibility and an excessively wide interval.
* Use the benchmark's characteristics with outward rounding, without imposed order date. Grid of 20 subdivisions per second in characteristic coordinate. Re-run ambiguous cases and both reference cases without delay at 40. Verify common result overlap and consistency with campaigns 46 and 47. Aim for a first contact interval below 50 ms. Retain unresolved cases.
* Check separately the order lag and reflections using a frictionless solution. Provide a valid bound on late recovery impossibility also outside the delay grid. Do not extrapolate service to intermediate delays or beyond 24 seconds.
