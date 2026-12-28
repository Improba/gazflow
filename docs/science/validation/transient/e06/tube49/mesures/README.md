# Does the ideal reflection describe the measured pressures?

**After the theoretical return to the sensor, the ideal model overestimates the pressure drop up to 15.43 bar.** At PT215, 49.970 m from the opening, the last sample at 310.60 ms yields a pressure drop of 35.56 bar in the calculation and 20.13 bar in the laboratory. This error exceeds the effect of the clock offset tested here.

[Protocol before extraction](protocole.en.md) · [Derived observations](mesures.json) · [CLI results](resultats.json) · [Pipe equations](../README.md)

## Test and comparison

The [SINTEF spreadsheet, test 11](https://zenodo.org/records/3928227) originates from S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang and S. W. Løvseth (2020), DOI 10.5281/zenodo.3928227, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The authors attribute to reflection at the closed end a slope change toward 0.18 s in the [pressure curves, § 4.1, figure 7](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12). This indication does not provide an independent passage time for each sensor.

The [reader](extraire.py) reuses the [origin check](../../azote/README.md). It identifies 36,355 common time points across the 16 pressure signals between −51.830 and +311.705 ms. For each channel, it subtracts the local median within ±100 µs of the starting median between −45 and −5 ms. This drop does not depend on a constant zero offset of the sensor. No individual temporal recalibration is performed.

The [comparator](comparer.py) queries `gazflow-back tube -` in two lots. The opening is at the midpoint of two halves of 61.654 m. The right half represents the experimental pipe. The pressures of the two halves are independent and the flow rate at each throat is sonic in the model. The experiment does not measure the simultaneous rejection of both sides.

Each path provides 51 drops, ranging from 181.18 to 310.60 ms approximately. The 816 path-date pairs are distributed according to the calculated arrival time of the echo. A second calculation deliberately extends the initial spread beyond its physical validity to isolate the effect of reflection in the model.

| Compared pairs | Count | Absolute error mean with bottom (bar) | Without return (bar) |
|---|---:|---:|---:|
| Before local echo | 627 | 4.696 | 4.696 |
| From local echo | 189 | 10.129 | 5.587 |
| Set | 816 | 5.955 | 4.902 |

On the 189 couples after return, the 19 absolute deviations decrease and the 170 increases when accounting for the bottom. Shifting the observation by −1 ms or +1 ms yields respectively 10.199 and 10.063 bar with the bottom. The apparent agreement of simple extension does not justify removing the reflection. Errors are already significant before its arrival. Sensors close to the bottom contribute more to the 189 couples. These results pertain to **a test**, involving common gas reservoir, wall, instrumentation, and opening.

## Re-reading in GazFlow

In [the pipe panel](../../../../../../quickstart.md#track-an-expansion-wave-in-an-isolated-tube), load the SINTEF sensors. The four paths PT201, PT212, PT215, and PT216 illustrate the openings, an intermediate distance, and the bottom. Their global abscissa is 61.654 m plus the distance to the cut. Observations remain masked if the inputs or sensor order changes. The navigator links the drops and their origin in the calculation. The CLI returns only the calculated quantities.

The `steel_drops_bar` series comes from [the real nitrogen wall benchmark](../paroi/README.md). The navigator displays it only for the same four sensors and at the same instants as the measurements. Its reading triggers no Euler calculation.

## Influence of the number of points per sensor

![Absolute error mean per sensor and number of points after reflection](../capteurs.svg)

The test has 51 points at PT216 compared to a single point at PT201 after theoretical return. The [graph](../figure.py) shows the average absolute errors of each sensor, rounded to the millionth of bar in reports, and assigns equal weight to each sensor. The mean error drops from 6.33 bar for the ideal model to 1.59 bar for the model with friction, then to 0.33 bar with steel. This sensitivity calculation uses the same data and preserves the same dates.

The average with steel remains below that of the ideal calculation for 15 out of 16 sensors. At PT206, with two points, the ideal calculation is closer. Transitioning from friction alone to steel worsens the errors at PT201 and PT202, each represented by a single point. These successive observations on the same test are correlated.

## Open the offline report

From the repository root, after building the engine image, generate an autonomous HTML file using the [report command](rapport.py).

```bash
docker compose run --rm --no-deps -T back sh -ec '
  cargo build --quiet --locked -p gazflow-server --bin gazflow-back
  python3 -B ../docs/science/validation/transient/e06/tube49/mesures/rapport.py target/debug/gazflow-back
' > azote.html
```

Open `azote.html` in the browser. Select a sensor and move the cursor. The gray background highlights the ideal model return. The file contains the 16 measured series, the ideal calculation recomputed by CLI, and the recorded results from the steel model. The data remains on the local machine. The exported CSV provides pressure drops in bar with decimal separator and semicolon delimiter. The last column equals 1 at the theoretical ideal return. The script recalculates the error for each sensor and compares it to the reports before generating the document.

## Reproduce the results

From the repository root, after building the engine image. The comparison and verification of interface values use the already provided derived observations.

```bash
docker compose run --rm --no-deps -T -v "$PWD/front/src/fixtures/nitrogen11.json:/tmp/observations.json:ro" back sh -ec '
  cargo build --locked -p gazflow-server --bin gazflow-back
  p=../docs/science/validation/transient/e06/tube49/mesures
  python3 -B "$p/comparer.py" target/debug/gazflow-back --check
  python3 -B "$p/interface.py" /tmp/observations.json
  python3 -B "$p/../figure.py" --check
'
```

To re-extract only the classifier, define `AZOTE_XLSX` on the [original file](https://zenodo.org/records/3928227/files/Exp11_N2_51.3bar_10.0C.xlsx?download=1). Python 3.10 or later and its standard library are sufficient.

```bash
p=docs/science/validation/transient/e06/tube49/mesures
out=$(mktemp -d)
python3 -B "$p/extraire.py" "$AZOTE_XLSX" > "$out/mesures.json"
cmp "$p/mesures.json" "$out/mesures.json"
```
