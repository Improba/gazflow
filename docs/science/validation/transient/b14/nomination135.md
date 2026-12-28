# GasLib-135. Nominal volumes for hourly withdrawals

The [GasLib-135 November 2021 file](https://gaslib.zib.de/download/testData/GasLib-135-v1-20211130.zip) carries unit `1000m_cube_per_hour` on the 105 flow values of the scenario. The [presentation article, section 2.1.5](https://www.mdpi.com/2306-5729/2/4/40) cites 40 and 660 with a notation in normal volume per hour. In this check, the multiplier 1,000 originates from the XML attribute of the file identified by its fingerprint. Omitting this factor would divide the mechanical power linked to the flow at fixed height and efficiency by a factor of one thousand.

The [reader](inputs135.py) separately verifies the six inputs at 660 000 and the 99 outputs at 40 000 m³ normal per hour, as well as the balance before modulation. With the reference density taken for the benchmark, 0.785 kg/m³, the 3 960 000 m³ normal per hour correspond to 863.5 kg/s. Cases B14 and the B14-BIS setting 135-11 apply 40 % of withdrawals, amounting to 345.4 kg/s before modulation. Unavailability pertains to an injection. The requested withdrawal follows the same profile as in nominal.

Starting from the root of the storage, on the original file of the campaign to be controlled, execute the following commands.

```sh
A=docs/science/validation/transient/b14
python3 -B "$A/inputs135.py" back/dat/GasLib-135.scn "$GAZFLOW_B14_FILE"
python3 -B -m unittest discover -s "$A" -p test_inputs135.py
```

The check starts from the XML outputs by reading the 25 hourly values for each of the 99 profiles per variant, including the two ends of the day. It enforces the grid, linear interpolation, and the sign of withdrawals. A threshold of 10⁻¹² kg/s on each converted setpoint covers the rounding error from volume-to-mass conversion and from the sinusoidal function. A transfer between two outputs is detected even if the sum remains exact. The requested mass results from the exact trapezoidal integration of the piecewise profile.

| Initial variant B14 | Maximum requested (kg/s) | Total requested mass over 24 h (kg) |
|---|---:|---:|
| Nominal | 348.854 | 29 842 560.00 |
| Peak | 355.762 | 30 031 457.29 |
| Unavailability | 348.854 | 29 842 560.00 |

The 7,425 values in the initial fingerprint file `f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512` satisfy this check. It neither validates the selected injections, nor the [machine controls](commandes135.md), nor the delivered quantities. The network revision and the daily files must also be checked before replay.

GasLib data, CC BY 3.0. See the [corpus notice](../../../../testing/corpus/README.md) and the source file attribution notices.
