# Work package 60, cost reduction and error control

The four axes are evaluated separately. A complementary test combines parcel refinement and the setpoint retained by the inventory controller. The tests preserve the counterexamples from previous lots and respect the [computation budgets](../testing/cpu-budget.md). Public data is used to compare simulations. Synchronized field measurements are missing to assess physical accuracy on these networks.

| Axis | Implementation and decision criterion |
| --- | --- |
| Transport | Save parcel refinement per pipe in restart. Select the zone on the historical couple at 75 s, then freeze this selection. On 1590 relaxation, compare the 100,728 hourly pressures against fine class values, separately at 75 and 37.5 s. Aim for less than 5 Pa per pair and separately control the temporal difference. Track parcel count, balances, and duration. |
| Inventory | Share the pilot correction with an external simulation adapter. Under the same naming convention, use uniform classes 0.001; modify only the final pressure of source_11 after 23 h. Aim for 0.05 kg at 75 s in no more than four iterations. Confirm at cold start and require less than 1 kg at 37.5 s with unchanged setpoint. Check all limits and balances at each step (10⁻⁷ kg). |
| Newton | Select Auto by default with retraction based on values outside the established domain. Verify the decisions and output identities. Measure in pairs on D14, distinguishing acceleration and measurement noise. |
| Thermal effects | Share radial coefficients; observe without preserving all states; compare the damped controller to the reference at 20 s. Retain tolerances, spatial mesh, and acoustic startup tracking. Measure rejections, number of stages, cost, and physical discrepancies. |

The [acceptance tests](../science/validation/transient/c05/pilotage60/README.md) specify inputs, re-read controls, and test limits on GasLib-4197. Other results are recorded in the [Newton](../science/model/newton60.md) and [thermal](../science/model/demarrage60.md) sheets.

## Results

The four changes are implemented. Refined simulation over a six-hour transit fails at 5.190 Pa. Extension to 24 h exceeds all three comparisons. The recovery pilot reaches the target in two corrections and the replay at fine steps, using the same engine and without retuning, yields a deficit of 0.760 kg at uniform classes.

The [cross-control](../science/validation/transient/c05/pilotage60/README.md#cross-check-without-new-correction) reuses the obtained setpoint and tunes 120 pipes. Deficits amount to 0.0418 kg at 75 s and 0.8094 kg at 37.5 s. The maximum discrepancy between the two meshes reaches 3.793 Pa over 100,728 hourly comparisons. The discrepancy against coarser uniform classes reaches 10.844 Pa.

The 80 Newton pairs reproduce the trajectories. The dampened thermal start reduces rejections from 311 to 137. The duration targets on D14 and GasLib-4197 remain open. The [matrix](../science/validation/README.md#qualification-of-work-package-60) distinguishes these observations from measurement-based validations.
