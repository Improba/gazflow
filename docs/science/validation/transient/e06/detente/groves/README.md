# R21 · Expansion speed in two other gases

**The shape of the ideal wave is compatible with the reading precision retained for these three series.** This conclusion changes on one point if the initial pressure values are altered. The data allow comparison of a waveform, without identifying an initial temperature or validating a rupture chronology.

![Pressure versus reduced velocity for methane at two distances and for argon](formes.svg)

## Where do the points come from?

The [memoir by C. H. Tiley, City University, 1989](https://openaccess.city.ac.uk/id/eprint/17971/1/277174.pdf#page=151) presents the experiments of Groves, Bishnoi and Wallbridge (1978) on a tube of 30.48 m and 60.3 mm in diameter. Figures 7.1 and 7.2, printed on pages 149 and 150, separate the measurements with symbols and the simulations with continuous lines. The centers of the distinct triangles for methane and the crosses for argon have been read. Overlapping or ambiguously assigned symbols, particularly the argon triangles, have been excluded. No point from Tiley's theoretical curves falls within the measured data. The distances are taken from section 7.2. Points from the same expansion stage are correlated.

The two common vertices serve as a scale and are excluded from the score. The values read are close to 7.74 MPa and 391 m/s, then 8.01 MPa and 329 m/s. These graphical references are not two independent measurements of initial conditions. The velocity w refers to a pressure level, distinct from the gas velocity.

## Shape test

The [perfect gas centered expansion](../README.md) provides the ratio

    k = 2 / (γ − 1)
    p / p₀ = ((k + w / w₀) / (k + 1)) ^ (k + 2)

We fix γ at 1.30 for methane and 5/3 for argon. The product γRT is imposed by w₀². The value of 300 K in the script serves only to factor this product. The verification also evaluates the analytical class `Fan` for each distance x at t = x/w, along its first path. This time is constructed from the graph, so no wave arrival is predicted blindly. The homogeneous model ignores impurities, friction, heat exchange, gradual valve opening, and real property variations.

Errors are given as percentages of the initial pressure, calculated from reading. The main hypothesis preserves the zero of the axis.

| Gas and distance | Points | Bias | Absolute mean | Absolute maximum |
|---|---:|---:|---:|---:|
| Methane at 1.83 m | 22 | +0.45 | 0.84 | 2.51 |
| Methane at 2.13 m | 19 | −2.32 | 2.33 | 4.14 |
| Argon at 0.914 m | 12 | −1.06 | 1.61 | 3.44 |

The global bias of methane masks a discrepancy between the two distances. The error discussion in [chapter 8](https://openaccess.city.ac.uk/id/eprint/17971/1/277174.pdf#page=196) estimates the first transcription at ±0.01 on pressure ratios and ±5 m/s. We add an assumption of ±5 pixels for the second reading, at nodes and endpoints, and combine the extremes independently. None of the 53 pairs of intervals separates. Add 0.101325 MPa to all pressures to test a manometric origin; this separates one pressure by 2.13 m. This sensitivity neither represents sensor calibration nor a confidence bound. It does not allow choosing a convention on the figure.

## Re-read.

The external PDF has SHA-256 `4416cc827bb5a89ecdb39905d4c0ed24768a5151aedabefb535bf5355269522d`. Using Poppler, the following command yields the areas whose marker centers are transcribed into [formes.py](formes.py), with origin at the top-left corner. The zeros and scaling factors come from full-page images at the same resolution. Execute this from this directory using Python 3.10 or later.

```sh
pdftoppm -f 152 -l 153 -png -scale-to 2500 -x 400 -y 680 -W 920 -H 700 "$PDF" /tmp/groves
python3 -B formes.py
python3 -B -m unittest test_formes
```

The comparison is exploratory and external to the network engine. The [nitrogen discrepancy at distance](../paroi_reelle/README.md) and the [rejection of accidents](../../README.md) remain in force.
