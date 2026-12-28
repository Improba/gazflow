# Tank · Check the passage time of a target pressure

The pressure calculations on the two air discharges are already known. The [same readings, geometries, and assumptions](../protocole.md) are retained. This new reading explores the date of the first passage without estimating a flow coefficient or changing the clock. The data has already been used in the model, and the command result on [the example](air.json) is known.

## Mathematical comparison prior to confrontation with measurements

Run the true control `gazflow-back vessel -` on perfect gases at γ = 1.1, 1.4 and 5/3. For each gas, start from a b/p₀ ratio of 0.1, then proceed to 0.7, and successively target 20%, 50% and 90% of the total pressure drop. Duration of 10 units V/(A a₀). Compare the 36 reduced times to the integral of dm/q until the target pressure using Simpson's composite rule with 4 096 panels, separating the sonic passage. Double the number of panels. Require a variation of less than 10⁻⁹ and a motor deviation below 10⁻⁷ in reduced time. Also check the 121 times for each series, the identity pV = mRT, the heat required to maintain T, and monotonicity. Do not publish in case of numerical failure. Examine separately the format rejections and domain rejections.

## Graphical reading

In each of the two panels of Figure 4 from Dutton and Coverdill, retain the targets p/p₀ = 0.80, 0.60, 0.40, 0.25, and 0.15, over 6 units of reduced time. For a monotonically decreasing pressure, each point whose entire rectangle lies above the target provides a lower bound for time by its left edge; each point entirely below provides an upper bound by its right edge. Retain the largest lower bound and the smallest upper bound, preserving the initial campaign’s reading margin (±0.162 and ±0.0115). Flag any empty or unbounded intervals on either side. Compare the two computed times at each finite interval. Do not interpolate between observations. These intervals do not constitute simultaneous confidence intervals, and targets on the same curve are correlated. None of these tests involves a gas network.
