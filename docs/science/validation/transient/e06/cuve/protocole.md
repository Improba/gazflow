# Isolated tank, benchmark protocol

Exploratory protocol from December 20, 2026, following reading of the figures and prior to execution of the Rust module on them. The figure, the points, and the qualitative indications from the authors are known. No coefficient will be adjusted. No blind test claim is made.

## Two air experiments

[Dutton and Coverdill, 1997, figure 4 p. 129](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7) compare two discharge scenarios. Both are retained, including the slow case where wall heat exchange should invalidate the adiabatic model. The measurements are symbolic readings, without raw data. The SHA-256 of the PDF read is `96e62ecae009da853ed70e65db0994c4a9126344bafafe141a8dded11b150f29`. No image from the article is redistributed.

- The 4 920 cm³ tank uses the convergent nozzle QN1.4 of 6.36 mm. The backpressure divided by the initial pressure is 0.085.
- The 29 100 cm³ tank uses the QN1.1 of 1.63 mm. The ratio is 0.093.
- Let τ = t A a₀ / V and P = p/p₀, where A is the throat area and a₀ is the initial wave speed. For an adiabatic ideal gas with γ = 1.4, the reduced model depends only on τ and the relative back pressure. The normalization values R = 287.053 J/(kg·K), T₀ = 298.15 K and p₀ = 1 MPa serve as reference values, with measured initial conditions outside the normalization. The calculation recovers reduced coordinates without reconstructing the experimental times in seconds. The effective area equals the geometrical area from τ = 0 onward.
- Extract the first mask with `pdfimages -f 7 -l 7 ijee924.pdf raw`. The grid has 3 021 × 4 591 pixels, origin at the top-left corner. In [the readings](points.json), both vectors point from the top-left to the top-right and bottom-left corners. Invert this affine transformation to account for rotation. The relative abscissas and ordinates extend respectively from 0 to 5 and from 1 to 0. The circle centers are identified by contrast between radii of 18, 25, and 32 pixels, then visually verified. Remove the legend and the imposed initial marker, retain the 48 other markers per curve.
- Report the signed bias (calculation minus reading), the mean and maximum absolute errors, without adjusting the clock. The authors indicate ±0.15 in τ and ±0.0075 in P at 95%. Count the rectangles intersected by the monotonic curve, then expand exploratively by ±0.012 in τ and ±0.004 in P for graphical reading. These margins represent approximately six pixels and are not a statistical estimate. The counting does not constitute a probability nor a qualification threshold.
- Integrate with a maximal time step of 0.005 in reduced time units, then 0.0025. Verify the stability of reduced pressures to within 10⁻⁸ and of reduced transition and balancing times to within 10⁻⁷.

## Mathematical verification

[Atkinson Science, example 6, tables 1 and 2](https://atkinsonscience.co.uk/PDFs/WebApps/Discharge%20of%20a%20Pressure%20Vessel%20Theory%20Guide.pdf#page=21) provides a comparison of calculations without measurements. Reuse the R from figure 5, 287.053 J/(kg·K), the intermediate equation yields 287.055. Preserve the ten distinct intermediate pressures excluding the origin and the last line extrapolated. Distinguish the sonic passage from the equalization time. Check the module using an analytical primitive at γ = 1.4 over eleven dates. Internal numerical thresholds of 0.01 Pa and 10⁻⁶ s on events. Do not adopt the final extrapolation as exact truth.

## Isothermal counter-test

After the first adiabatic comparison, test the other thermal boundary on the same points, with unchanged cross-section and no adjustment, while maintaining the gas at its initial temperature. Verify the first law of thermodynamics with the heat added to the gas. The equalization time and pressure are obtained by integrating the throat law. No time step is imposed in the isothermal branch. This second test remains exploratory.
