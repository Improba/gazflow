# MFS4 · Mass balance identifiability on H₂-SimNet `down`

Measurements R12 do not close the mass balance. MFS4 remains identifiable even if inventory variations and leakage flows are assumed exactly known. The feed flow rate is neither observed nor prescribed. This conclusion is structural and independent of sensor precision.

## Boundaries and inventory

Export `save_model_data_down.m`, subsystem 462, and Simscape topology each link CSV flow rates to their physical location.

| Flows | Block | Position and status |
| --- | ---: | --- |
| Supply | 55 | Controlled pressure difference source at the outlet of reservoir 1, without flow rate measurement |
| MFS1 | 311 | Rejection G5 to reservoir 316 |
| MFS2 | 210 | Inlet of chamber 205 of 1 m³, internal to the network if its inventory is counted |
| MFS3 | 218 | Rejection G3 to reservoir 200 |
| Rejection G4 | 222 | Restriction to reservoir 224, without flow rate measurement |
| Rejection G6 | 215 | Restriction to reservoir 217, without flow rate measurement |
| MFS4 | 196 | Between pressure source 111 and the inlet of pipe P6, before final reservoir 195 |

The volume of the six pipes P1/P2/P3/P4/P7/P8 upstream of MFS4 is 86,290.8 m³. The seven pipes have dynamic compressibility activated. Pipe P6, carrying 376.8 m³ downstream of MFS4, is excluded from the main control volume. If the chamber is also excluded, its flow MFS2 crosses the boundary. Taking outlet flows as positive, mass conservation yields

\[ q_{\mathrm{MFS4}} = q_{55}-q_{\mathrm{MFS1}}-q_{\mathrm{MFS2}} -q_{\mathrm{MFS3}}-q_{\mathrm{G4}}-q_{\mathrm{G6}} -\frac{d}{dt}\sum_{i\,\in\,\{1.2,3.4,7.8\}} m_i. \]

If the chamber is included, its mass enters the sum and MFS2 disappears from the global equation, since it measures internal mass transfer. Reservoirs and three sources prescribe pressures or pressure differences. Their controls provide no imposed flow.

## Proof by flow perturbation

We follow the path from supply to MFS4. The numbers are Simscape block identifiers.

```text
réservoir 1 → source 55 → conduites 47 et 48 → source 239
→ conduites 49, 309, 106 et 221 → restriction 172 → source 111 → MFS4 196
```

At a given instant, add the same δ to each flow along the path, at both ends of each traversed pipe. This perturbation simultaneously adds δ to the inlet and δ to the outlet of each pipe. It preserves the net flow at each junction, the mass variation in each pipe, and the three observed flows. It also leaves unchanged the rejections G4 and G6. Yet MFS4 varies by δ. The program constructs this perturbation, computes the residual of each junction equation, and verifies that it equals zero. If the boundary is extended to reservoir 195, the same argument applies to pipe P6 and closes on the unmeasured rejection to that reservoir. In this case, MFS4 becomes an internal flow.

The evidence pertains only to conservation equations. Adding loss laws, thermal states, and Simscape dynamics would constrain flow rates along the path. A reconstruction based on this approach would constitute a different problem than causal balance of measurements. Fixing temperature or missing withdrawals by convention does not provide these observations.

## Measurements that would close the balance

- On the main volume, it would be necessary to measure the mass flow rate at source 55, as well as the two outlets G4 and G6, or to measure their net aggregated difference. It would also be necessary to measure the internal gas mass in the six pipes, or the density state representing each of them.
- The twelve sensor blocks export junction pressures and have the temperature path disabled. Volumes are known, but internal density and temperature states are not. Computing linepack from pressure requires an average or field pressure-temperature state per pipe, as well as the effective gas properties. Terminal pressures alone do not determine this state.
- A local balance on pipe P6 alone would suffice by adding a flow meter at the inlet of reservoir 195 and an inventory measurement in P6. MFS4 would be derived from the measured outlet flow plus the variation of this inventory. Discretizing conservation over measurement dates would yield an average flow over the last complete window, thus fixing its causal timing.

No estimator or interval per balance is evaluated here. Calibration errors do not indicate the magnitude of free flows in the evidence. The new series do not provide additional instrumentation established at these boundaries.

## Certificate reproduction

This check runs with the standard Python library and the already available local archive. It reads only the nominal `.slx` `down` and the export script, without launching MATLAB or reading CSV files.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B audit.py "$HOME/Downloads/H2-SimNet-Dataset.zip" > nouvel-audit.json
cmp audit.json nouvel-audit.json
```

The model fingerprint matches that of folder D01. Two executions produced the same certificate, with zero residual at each junction. The check rejects a perturbation whose last connection is missing.
