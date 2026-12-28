> English translation. [Original evidence file](protocole.md) preserved verbatim.

# Test the first reflection on nitrogen discharge

The plan was fixed before extracting the deviations on this window. The test, its extrema, and several prior comparisons are already known. This is an exploratory comparison on the [same test 11](../../azote/README.md). Thermal and wall corrections studied elsewhere are not adjusted here.

1. Reacquire the sixteen internal pressures PT201 to PT216 from the SINTEF classifier and their distances to 10 °C. Verify the fingerprints, units, and sampling rate. Use the median of each channel from −45 to −5 ms as a local reference. Compare the **drops** in bar.
2. Represent the experimental tube as the right half of a symmetric tube cut in half. The other half does not communicate with this half. Each half measures 61.654 m. Take a diameter of 40.8 mm, an initial pressure of 51.3 bar absolute, 283.15 K, and a back pressure of 1 bar absolute. The assumed reflection is that of a rigid wall.
3. Query the CLI in two batches of eight positions. For each calculation step from rank 70 to rank 120 inclusive, compare the departure time with a zero-start rank. This covers the entire interval between first contact with the ideal bottom and return to opening, on the calculation grid.
4. Take the median of measurements within ±100 µs of each date, without shifting the start time. Repeat at −1 ms and +1 ms to describe sensitivity to an uncertain temporal origin. This variation does not constitute a confidence interval.
5. To isolate the effect of the bottom in the model, also compute the simple expansion that would propagate without reflection. Before each sensor return, check the equality of the two models. After the theoretical return, compare the mean absolute errors on the same sensor-date pairs. Count separately improvements and degradations. Also publish the per-channel deviations and the largest signed deviation in absolute value. No exclusion is made based on agreement quality.
6. The observations are correlated. A better agreement neither validates a real network opening nor confirms calculated temperatures or flow rates. The reflection times used to distribute the observations are predictions from the ideal solution, without independent acquisition of the front.
