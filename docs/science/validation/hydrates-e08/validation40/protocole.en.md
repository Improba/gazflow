> English translation. [Original evidence file](protocole.md) preserved verbatim.

# R23 · Comparison protocol

Compare against the Nixdorf and Oellrich branch as loaded by E08. Retain the two exclusions without adjustment, and publish them in the report as well. The observations within these bands remain accessible for reviewing the physics prior to exclusions. The reference case is limited to two publications describing their own dissociation measurements with identifiable methods and uncertainties.

- Dickens and Quinby-Hunt, Table 1, deionized water and methane series. Retain the full dataset, NIST SRD 156 set 39. The seawater series is used exclusively for rejection checks.
- Maekawa (2001), Table 1, methane pure in distilled and deionized water. Retain the full dataset, lines 1 to 30 of SRD 156 set 352. The table includes some measurements from Maekawa (1998). The block is counted once. Pairs with the same nominal value in the same table are retained when they have distinct temperatures. Values involving ethane or NaCl are used exclusively for rejection checks.

Use the source uncertainties as half-widths for nominal comparison. Examine sensitivity to an additional half-unit rounding for the four published coordinates. Interpret the archived equilibrium pressure as absolute pressure, without barometric correction, and compute sensitivity to a one-atmosphere shift. This exploratory shift represents a possible conventional error.

1. Report separately the pressure nominal residuals T and temperature nominal residuals P. The latter inverts the same interpolation and does not constitute an independent reference case.
2. Report compatibility with the monotone enclosure used by E08. For a less permissive reading, enclose the linear curve residuals by shifting all supports and the measured point by their half-widths. Verify strict monotonicity in both axes.
3. Distinguish between a nominal pressure outside supports and a nominal pressure covered whose interval is not covered. Preserve out-of-domain measurements in the report without extrapolation. Identify any intersection between the pressure interval and an excluded band.
4. Flag resolved inversions, i.e., pressure below and temperature above, for two disjoint intervals, between each new point and Nixdorf supports. Count separately the observations and the pairs. The absence of inversion is a necessary condition for monotonicity and does not qualify a new range.
5. For program controls, isolate the composition, salt, humidity, their units, and pressure. Use **a synthetic dew point** when the dissociation table does not measure it. Preserve this distinct replay from the physical validation balance.
