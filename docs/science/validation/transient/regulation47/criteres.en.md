> English translation. [Original evidence file](criteres.md) preserved verbatim.

# R05, service during the sixteen seconds of recovery

The protocol of December 22, 2026, is fixed prior to computation. The [bench results](../regulation42/README.md) and the [first contact](../regulation46/README.md) are known. Both hold-ups remain rejected.

Apply exactly the parameters A and B from the [bench](../regulation42/criteres.en.md), with recovery at the prescribed time and continuous hysteresis reading. Propagate the two invariants using the signed Darcy term and return to both boundaries. Enclose the three orders within their thresholds, including node transitions. Verify the consistency of the run, the bounds of the two ports and the tank inventories, as well as the critical operating regime over the sixteen seconds. The return from the valve must be able to affect the tank over this horizon.

* Use two meshes with 20 and 40 characteristic coordinate subdivisions per second. Require overlap between the order enclosures and the final inventory enclosure. Target the fine mesh with a width of no more than 50 ms on the second opening and 0.10 kg on the final inventory. In case of failure, document the result without separate adjustment between A and B.
* Only conclude delivery if all physical checks are continuously satisfied. Check the sign of the connection flow rate and the first possible influence of the second opening.
* Compare the three orders of the Euler mesh 256 and the cell characteristics at 2 048 cells, then the final Euler linepacks of the three meshes, to the continuous results. Include published roundings and retain undecided cases. Verify the first-order restriction of campaign 46.
* Check separately the signed calculation, the frictionless case with reflection, and the rejection of incompatible trajectories or orders. The test does not qualify any real delay nor service after 16 seconds.
