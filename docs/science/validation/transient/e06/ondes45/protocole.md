# Protocol for reading the reflection at the junction

Exploratory study defined after visual inspection of Figures 3 and 4 of [Torregrosa et al.](https://doi.org/10.3390/app7050480), prior to computation. Asymmetry and the sign of the reflections are already visible. No physical calibration or acceptance threshold is applied.

- Retain the five experimental panels, four signals per panel. Extract from the graph, on each column between 76 and 86 ms, the vertical median of pixels of each color. Leave masked columns empty.
- On each trace, identify the first crossing in absolute value of half the median level between 82 and 84 ms, held over three columns. Also examine 30 and 70 %. Compare the transmission time to the average of the incident and reflected times, increased by 0.15 m/c. Take c as = 343 m/s, sensitivity to 330 and 355 m/s.
- Compare the pressure medians between 1 and 3 ms after each front, normalized to the incident one, against the acoustic coefficients of the three-pipe compact node: −1/3 for reflection, +2/3 for transmission. Verify sensitivity to a one-pixel shift and to the threshold choice. Also publish the pressure in kPa and the reading coverage.
- Keep distinct the trace reading and the experimental biases, particularly the subtraction of a separately acquired incident signal. The comparison focuses on the first reflection at the junction, before any return from open ends.

## Supplement on closed domains

Before computing the modes and after visual inspection of [Figure 9 of Yoshioka and Morikawa](https://doi.org/10.9746/sicetr1965.12.215), retain the two networks and two pathways. Manually read the last three troughs visible by trace and the crest preceding each of them. Read these in the framing described in the [report](README.md). The first oscillation is barely visible. The origin times and pressure origins are excluded. No restart of a test is performed to adjust the other.

Compare the average interval between troughs to the fundamental acoustic period for rigid bottoms, a pressure-imposed inlet, and a compact node without losses. Maintain the same wave speeds as on the junctions. Compare the three crest-to-trough excursions to that of this mode alone, excited by the nominal step of −100 mm of water column. The ratio of last to first excursion is independent of the actual value of the step. Present sensitivity to ±5 pixels on extrema, ±2 on grid markers and scales. High-frequency content, damping, and instrumental precision limit the interpretation of the single mode.

## Added sensitivity after reading the deviations

The observed damping and the delay of the lossless mode motivate an exploratory complement. Restart the first mode with the first-order thermoviscous correction of [equation 2-58](https://doc.comsol.com/6.3/doc/com.comsol.help.aco/AcousticsModuleUsersGuide.pdf#page=348). Air assumed at c = 343 m/s, γ = 1.4, ν = 15 mm²/s, Pr = 0.71. Compute the amplitude ratio at two periods and the corrected period. Isolate the effect of the thermal term by subtraction, keeping viscosity unchanged. No parameter derived from inversion of oscillograms.

On the junctions, the return T1 to port 2 shows the green front masked by the purple. Keep the numerical result of the crossing event and additionally indicate the first isolated crossing. Do not interpret the shift between the two as a propagation time.
