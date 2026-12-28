# Vessels, pressure waves and hydrate risk

[Documentation](../README.md) · [Choose a study](../parcours.md) · [Step-by-step guide](../quickstart.md)

Each example has its own geometry, fluid and boundary conditions. A vessel calculation, a tube experiment and a route prepared for a drill answer different questions. Check the evidence for the specific model before interpreting a pressure trace.

## How long can the reservoir supply 7.5 kg/s?

In a [simulated vessel test](../science/validation/transient/regulation46/README.md), the reserve reaches its minimum between
4.308989 and 4.309231 s. The last grid point showing service, 4.3125 s,
is already past that threshold. You can study the planned fallback at
4 s. The calculated margin assumes an instantaneous reduction in
withdrawal with no measurement delay.

In [both tests after flow reduction](../science/validation/transient/regulation47/README.md), service holds throughout the
16 simulated seconds. The engine with 256 cells places the second valve
opening up to 42.3 ms too late.

**What if the fallback is late?** In [case A](../science/validation/transient/regulation49/README.md), a 400 ms delay in
reducing withdrawal still leaves gas at 16 s. Yet the vessel reaches
its minimum between 16.148 and 16.174 s. The valve opens a second time
too late to guarantee service.

## How much does temperature affect blowdown?

In **Étude transitoire → Décharge de cuve**, run the 50 L air example.
Pressure reaches 1.5 bar absolute in **19.83 s** without heat input and
in **24.17 s** at constant temperature. Move the slider to 21 s to see
the difference. [Replay the file with the CLI](../quickstart.md#compare-two-vessel-blowdowns) · [Equations and measurements](../science/validation/transient/e06/cuve/etude/README.md).

Select **Ajouter l’échange thermique fini** and enter **20 W/K**.
The wall stays at 298.15 K. The gas cools and then warms up.
It reaches the target in **24.37 s**, slightly later than in the isothermal
case. The first two curves therefore do not guarantee bounds.
[Compare with 96 readings from two other vessels](../science/validation/transient/e06/cuve/echange53/README.md).

![50 L blowdown under three thermal assumptions, with a reading at 21 seconds](../assets/cuve-echange.png)

Another effect matters in a network. One gas parcel may be in contact
with several wall cells. GazFlow [computes these exchanges together](../science/validation/transient/paroi53/README.md).
Between two symmetric walls at 290 and 310 K, the parcel stays at 300 K
regardless of the direction used to describe the pipe.

## When does the wave return to the break?

In **Étude transitoire → Onde de détente en tube isolé**, load the
SINTEF sensors, then select **Calculer la détente**. The model assumes
ideal nitrogen initially at rest in a straight tube with both ends
closed. An instantaneous cut creates two outlets. Calculation stops
when the wave first returns to either outlet, at **310.60 ms** in this example.

![Four sensors from the nitrogen test with calculated and measured pressure drops at the final instant](../assets/tube-azote.png)

By then, the calculated pressure at sensor PT215 has dropped by
**35.56 bar**. The measured drop is **20.13 bar**. This discrepancy
limits the ideal model to propagation studies. The calculation does
not apply to a rupture on the network in the form.

The **Acier** row gives **20.82 bar** at PT215, from a
[separate real-nitrogen calculation](../science/validation/transient/e06/tube49/paroi/README.md). Over the 189 points after the
theoretical return to the sensor, the mean absolute error is 10.13 bar
with the ideal model, 2.63 bar with real nitrogen and friction, and
**0.46 bar** after adding heat exchange with the steel. These precomputed
results cover a single test.

[Compare all 16 sensors offline and export to CSV](../science/validation/transient/e06/tube49/mesures/README.md#open-the-offline-report) · [Reproduce the study](../quickstart.md#track-an-expansion-wave-in-an-isolated-tube) · [Equations and mass balance](../science/validation/transient/e06/tube49/README.md) · [Results at all 16 sensors](../science/validation/transient/e06/tube49/mesures/README.md)

## What can I prepare for a rupture drill?

The [drill sheet](../quickstart.md#prepare-a-rupture-drill) locates the incident along an oriented route. It
records the opening and back pressure without creating a hydraulic
scenario. [Wave returns on five air test rigs](../science/validation/transient/e06/retours47/README.md) still show discrepancies
in period and amplitude. The engine rejects pipeline rupture simulations.

On a [twenty-branch compressed-air test rig](../science/validation/transient/e06/branches50/README.md), the independent calculation
places **13 of 24 crossings** within the chart reading uncertainty.
The other 11 are too early. At the smallest opening, the 17% drop reaches
the last branch at 8.29 s in the calculation, compared with about 9.32 s
in the record. With [a different assumption for the outlet area](../science/validation/transient/e06/branches51/README.md),
the delay increases to 9.87 s and only 12 of the 24 delays fall within
the uncertainty. Reverting to the original area with [flow-dependent heat transfer](../science/validation/transient/e06/branches53/README.md)
gives a delay of 11.08 s. All 24 crossings are too late.
This law remains confined to the research benchmark.

![Drill sheet with route direction, opening position and local diameter](../assets/exercice-rupture.png)

[Worked exercise on pressure echoes](../science/validation/transient/e06/retours47/exercice.md) · [Measurement discrepancies and range of validity](../science/validation/transient/e06/README.md)

## How do branches affect a rupture?

The [51.3 bar research benchmark](../science/validation/transient/e06/ramifie54/README.md) compares the two sides of a methane
pipeline rupture with equal initial linepack. By 310.6 milliseconds,
the side with three branch connections has released **44.9 g more** than
the straight tube, even though its flow rate is lower at that instant.
The result still needs comparison with a high-pressure branched test.
The network engine continues to reject accident simulations.

![Flow and mass released at each exposed end for a straight tube and a side with three branch connections](../science/validation/transient/e06/ramifie54/courbes.svg)

## Can the model predict hydrates in a mixture?

The [experimental methane and CO₂ model](../science/validation/hydrates-e08/melanges54/README.md) reduces some dissociation
pressure errors but increases them for two series. The tool therefore
continues to report hydrate risk for these mixtures as **indeterminate**.
