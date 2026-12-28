> English translation. [Original evidence file](controle.md) preserved verbatim.

# Additional check of shape consistency

After comparing the 42 repeated passages reproduced by the convection calculation, compare the pressure series itself. Use all observations from PT206 to PT216 from the first passage at 2 bar at PT201 until the end of the window at 170 ms. The local drop is relative to the median of each sensor. Only one common time shift, shared across all channels and all drops, determined at PT201 at 2 bar, is allowed by calculation. Do not realign the other levels. Linearly interpolate the calculation to the observed instants. Distinguish a sensor still at rest from one already reached, providing also the error after the first observed drop of 2 bar in each channel, if present.

Compare on 1 024 and 2 048 cells the Darcy constant 0.010 calculation, the calculation with assumed sand roughness of 0.25 µm, and the same with convection. Report the mean absolute and maximum deviation per sensor, the bias, and the fraction exceeding 1.2 bar (sum of the two pressure uncertainty amplitudes, without associated confidence level). Convection must reduce the global mean absolute deviation after arrival on both grids compared to each of the other two variants. Preserve local deteriorations and dates of maximum deviation. No value of this check is used for tuning.
