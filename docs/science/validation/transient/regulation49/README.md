# R05: until what delay does the service still hold?

**With the same delay on measurement and on reversal, the tank serves 24 s at 400 ms in A and 300 ms in B.** These are the last common delays that pass over a 50 ms grid. The previous points also pass. The subsequent points fail during peak demand. This grid does not allow distinguishing between each intermediate delay.

**With 400 ms delay on the only reopening in A, the balance at 16 s yields a misleading conclusion.** The tank delivered the requested 69.6 kg and still has between 166 and 180 g above its minimum. It nevertheless reaches its limit between **16.148129 and 16.173021 s**. The second opening cannot assist before 17.837240 s. Service is rejected at 20 s and 24 s.

## Two distinct delays

The [benchmark](../regulation42/criteres.en.md) starts from a 3 kg/s withdrawal and a 11,250 kg tank with a minimum of 11,238 kg. The peak is 7 kg/s in A and 7.5 kg/s in B. The requested flow returns to 3 kg/s at 5 s in A and 4 s in B, plus the b-delay of reopening. The regulator, on its side, controls the valve based on a continuous pressure measurement that is m seconds old. These two delays apply in parallel.

| Measurement delay m | Reopening delay b | Service in A at 24 s | Service in B at 24 s |
|---:|---:|---:|---:|
| 0 ms | 0 ms | 92 kg | 90 kg |
| 200 ms | 0 ms | 92 kg | 90 kg |
| 0 ms | 200 ms | 92.8 kg | 90.9 kg |
| 200 ms | 200 ms | 92.8 kg | 90.9 kg |
| 400 ms | 0 ms | 92 kg | 90 kg |
| 0 ms | 400 ms | Rejection after 16 s | Rejection before reopening |
| 400 ms | 400 ms | 93.6 kg | Rejection before reopening |

In A, with reopening at 5.4 s, the first recall occurs around 7.736 s if the measurement is instantaneous, around 8.397 s if it is delayed by 400 ms. The valve opening also starts later, but only by 400 ms. The valve thus supplies more gas during this first sequence. At 16 s, the margin with delayed measurement exceeds 1.667 kg. The result does not allow recommending a delayed measurement. It shows that the risk cannot be summarized by the sum of the two delays nor that the case where each delay is maximal is the most critical.

In B, delayed measurements of 200 ms and 400 ms alone trigger a recall before the end of the second rise. At 400 ms, the valve rises from 3.078 to 3.216 s for a total rise of 4 s. The descent then resumes from the achieved position. Adding full ramps would produce a different control signal.

## After the second opening

The following figures use a mesh of 40 subdivisions. Arrival refers to the time of the second opening plus 4 s of propagation. The minimal margin covers the 24 s continuous period. The last column measures the remaining margin at 24 s. The additional delivery compared to the reference case without delay corresponds to the extended peak.

| Test and common delay | Mass served at 16 / 20 / 24 s (kg) | Arrival at the tank (s) | Minimum margin (g) | Margin at 24 s (kg) |
|---|---:|---:|---:|---:|
| A, 0 ms | 68 / 80 / 92 | 17.845911 to 17.849004 | 472.029 to 473.394 | 24.320 to 24.376 |
| A, 400 ms | 69.6 / 81.6 / 93.6 | 18.729244 to 18.732441 | 11.415 to 12.932 | 23.577 to 23.626 |
| B, 0 ms | 66 / 78 / 90 | 19.379648 to 19.387192 | 515.245 to 516.214 | 19.171 to 19.243 |
| B, 300 ms | 67.35 / 79.35 / 91.35 | 20.055502 to 20.064417 | 14.114 to 15.235 | 16.932 to 17.003 |

The 20 s horizon would still be too short in B at 300 ms. In the four above tests, the 24 s calculation includes the return of the second opening and also checks the subsequent valve recall.

## Delay limits and rejection

The [contact under sustained point](../regulation46/README.md) precedes the first possible influence of the valve, even with instantaneous measurement. This provides an independent impossibility bound of m ≥ 0.

| Test | Last common delay served tested | Service impossible if b exceeds | Instant of contact before retraction |
|---|---:|---:|---:|
| A | 400 ms | 411.279 ms | 5.410897 to 5.411279 s |
| B | 300 ms | 309.231 ms | 4.308989 to 4.309231 s |

Among the 28 couples and scenarios of the [protocol](criteres.en.md), 22 pass the 24 s test. Five fail before retraction: A at 450 ms on both paths, B at 350, 400, or 450 ms on both paths, and B at 400 ms on the retraction alone. The sixth rejection occurs in A after 16 s. No rejection is based solely on interval overlap with the inventory limit.

## Verification and scope

The [method](preuve.md) extends the [continuous calculation to 16 s](../regulation47/README.md). It reuses the arithmetic and Darcy friction characteristics with signed friction. Controls are recalculated on each trajectory. The enclosure includes node values, port boundaries, and the valve critical regime. The 20 subdivision calculation covers all lines. The five lines at 40 subdivisions retrace both benchmarks without delay, the last common grid delays preceding campaign 46 contact and the late failure in A. In this last case, the enclosure width decreases from 76.004 to 24.892 ms.

The values describe two synthetic experiments on an ideal isothermal perfect gas, without convection, an ideal tank, and a valve with constant velocity. The method is independent of the solver. It does not measure its error for these new cases. A instrumented chain, distinct clocks, sampling, progressive retraction, or another valve law could alter the decisions. No operational delay or service beyond 24 s is qualified.

Starting from the deposit root, with Python 3.11 or later and its standard library, respect the [CPU budget](../../../../testing/cpu-budget.md). The first Python command runs targeted tests. The second recalculates the 33 trajectories and compares the full result.

~~~sh
d=docs/science/validation/transient/regulation49
python3 -B -m unittest discover -s "$d" -v
python3 -B "$d/retard.py" | cmp - "$d/resultats.json"
~~~

In the [results](resultats.json), `orders_us` provides the dates of order application and `wave_us` gives the earliest possible influence of the third order. For a rejected branch, this latter date may exceed the proven contact `contact_us`. No delivery is credited. Keys 16, 20, and 24 provide the mass served in grams and the minimal and final margins in milligrams for the only covered time horizons. Time intervals are in microseconds. Bounds are rounded outward.
