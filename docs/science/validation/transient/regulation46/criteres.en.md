> English translation. [Original evidence file](criteres.md) preserved verbatim.

# R05, control protocol for the first contact

Fixed the 21 in December 2026 prior to the new calculation. Historical results [historical](../regulation42/README.md) are known, including B. The two peaks remain rejected. No new blind reserves.

Exactly restart the [reference case](../regulation42/criteres.en.md) while maintaining the peak, first A, then B without re-adjustment. Search for the first order at 11,245 kg and the first contact at 11,238 kg. The continuous comparison model detects the threshold without delay. The kernel grid continues to control from the last accepted step.

* Solve on the characteristic triangle before the reflected wave, up to 6 s at most, with the exact Darcy profile subtracted. Use interval arithmetic, the trapezoidal rule with remainder overestimation, and an interpolation whose error is included. Employ 20 then 40 subdivisions per second for both characteristic coordinates.
* Require overlap of both enclosures at each threshold and a maximum width of 1 ms at 40 subdivisions for the contact. Verify that the contact occurs before the first possible influence of the valve and the return of the initial disturbance. Otherwise, reject the conclusion. Also check the frictionless case against the exponential solution.
* Compare separately the two historical references, the three contact dates B07, and the start times of rejected time steps. Include the half-microsecond rounding of published contacts to six decimal places. Assert a delay only if the intervals are disjoint.
* Measure the temporal margin at the historical decision point and in the inventory. Verify the local effect of an instantaneous rollback to 3 kg/s. For the second opening, compute the earliest possible arrivals based on published orders and four seconds of transit time. No extension of the service decision beyond 16 s, no qualification of a real actuator.
