# R05: at what time should the peak be reduced?

[Control after reduction of withdrawal](../regulation47/README.md) · Second order, inversions and service over 16 s.

**In test B, the tank reaches its minimum between 4.308989 and 4.309231 s if the peak is maintained.** At 4.3125 s, the last instant served on the three grids of the [benchmark](../regulation42/README.md), contact has already occurred in the continuous model. The planned withdrawal at 4 s leaves between 308.989 and 309.231 ms before this contact.

The calculation bounds the first passage to 11,238 kg in the tank. The control reads pressure without delay and the withdrawal can be instantly reduced to 3 kg/s. The results apply to the equations and parameters of this synthetic case.

| Test | Contact if peak maintained (s) | Withdrawal decision (s) | Inventory above minimum at decision (kg) |
|---|---:|---:|---:|
| A, 7 kg/s | 5.410897 to 5.411279 | 5 | 0.472617 to 0.472806 |
| B, 7.5 kg/s | 4.308989 to 4.309231 | 4 | 0.515649 to 0.515810 |

After the valve closure, the inventory recovers to at least the first possible valve influence. The wave takes four seconds to reach the tank. The first-order arrival occurs between 1.497306 and 1.497411 s for A and between 1.300289 and 1.300376 s for B. Even transmitted without delay, this order cannot prevent contact if the peak continues.

## Mesh error

Each delay is measured from the continuous contact. The last column indicates the last instant of this strictly anterior clock before continuous contact for the continuous trajectory. It does not account for any reaction delay.

| Test | Cells | Valve B07 contact delay (ms) | Delay of last served instant (ms) | Last instant before contact (s) |
|---|---:|---:|---:|---:|
| A | 64 | 143.512 to 143.895 | 88.721 to 89.103 | 5.375 |
| A | 128 | 59.470 to 59.853 | 57.471 to 57.853 | 5.40625 |
| A | 256 | 25.074 to 25.457 | 10.596 to 10.978 | 5.40625 |
| B | 64 | 30.201 to 30.443 | 3.269 to 3.511 | 4.25 |
| B | 128 | 14.954 to 15.196 | 3.269 to 3.511 | 4.28125 |
| B | 256 | 7.430 to 7.672 | 3.269 to 3.511 | 4.296875 |

The historical characteristic reference is also delayed. For B, its delay lies between 2.038 and 2.280 ms at 1 024 cells, then between 0.957 and 1.199 ms at 2 048 cells. The reduction of error between meshes was not sufficient on its own to bracket the contact.

## Wave return and second opening

The hydraulic disturbances caused by the return to the tank may reflect back at the valve as early as 13 s for A and 12 s for B. They may thus affect the sixteen seconds of the benchmark. Conversely, with historical valve opening orders at 2 048 cells, the earliest possible arrivals of these new openings at the tank are at **17.849608 s for A and 19.386718 s for B**, rounded up to the next second. These two upper bounds assume the published orders. The calculation does not bound the date of the second continuous command.

The historical verdict remains unchanged. Both holds are rejected. Restarts deliver 68 and 66 kg over sixteen seconds on the tested meshes. The bracketing of the first contact does not guarantee the full continuous-time deliveries nor a real-site service duration.

## Reproduction

The [protocol](criteres.en.md) was defined prior to the computation. Its SHA-256 value is `237aafad210d36fa2b777042af327bfa42881a0de6c916514df8972e7a974a86`. The [demonstration](preuve.md) details the assumptions, the overestimations of derivatives, and the interval-based calculation. The new reference uses characteristics with a different discretization and without kernel calls. The width of the contact enclosure decreases from 1.530 to 0.382 ms for A and from 0.967 to 0.242 ms for B between 20 and 40 subdivisions per second.

The check of the Darcy constant detected an error in the first overestimation of the remainders. The intervals published here use K ≤ 10.8 and K/2 ≤ 5.4, with both intended grids and initial criteria.

Starting from the deposit root, execute the following commands using Python 3.11 or later with its standard library.

```sh
d=docs/science/validation/transient/regulation46
python3 -B "$d/contact.py" | cmp - "$d/resultats.json"
python3 -B -m unittest discover -s "$d" -v
```

The [tests](test_contact.py) re-read the [results](resultats.json), verify rounding and overestimations, and compare the two grids against the exponential solution without friction. The fields in `_us` and `_mg` are integer bounds in microseconds and milligrams. The delay tables follow the increasing meshes.
