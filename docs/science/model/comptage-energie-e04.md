# Energy reconstruction by interval

E04 reconstructs a count over a delivery perimeter and a UTC grid of half-open intervals `[début, fin[`. The model requires incremental volumes or a previously integrated flow rate on each interval. A measurement of pressure, temperature, or compressibility must represent the corresponding volume. For variable conditions, split the intervals into adapted sub-periods before summing. The correction applied to independent mean values of flow, pressure, and temperature does not guarantee the same integral.

## Bases and equations

For a dry gas with absolute temperature `T`, absolute pressure `p`, and compressibility factor `Z`, the amount of substance is `pV/(ZRT)`. Conservation of this amount yields the reference volume and the superior energy of the interval.

```text
V_ref = V_mes (p_mes / p_ref) (T_ref / T_mes) (Z_ref / Z_mes)
E_PCS = V_ref × PCS_ref
```

Volumes are in m³, absolute pressures in Pa, temperatures in K, `Z` is dimensionless, and `PCS_ref` is in kWh per m³ at the declared volumetric base. A volume already expressed at this base directly enters the product. The counting temperature fixes the volume base. The combustion temperature fixes the PCS base. Both must be provided separately. The humid mode, gauge pressure, PCI, and PCS base change are outside the scope of this method. Reference conditions follow the sets used for the [PCS of the engine](calorific-iso6976.md).

The factors `Z_mes` and `Z_ref` and the PCS originate from documented series. The model accepts an explicit substitution with source, versioned method, and pattern. An output D02 or C04 may serve as a substitution in the form of a prepared and declared series by the caller. The volume calculation imposes no default value for `Z`, and energy requires an exploitable reference PCS. A representative PCS for a period is the ratio of known energies to the associated volumes within the same time intervals, provided the associated volume is strictly positive. Molar composition, Wobbe index, and humidity effects require their own observable inputs.

## Uncertainty and coverage

Each positive quantity may declare a symmetric absolute error bound in its own unit. Strictly positive factors remain strictly positive over their entire range. Volume admits a lower bound of zero. For positive intervals, products combine their endpoints with the same sign. For a quotient, the lower bound uses the numerator's lower bound and the denominator's upper bound. The upper bound uses the numerator's upper bound and the denominator's lower bound. Accumulation adds bounds across intervals, including if calibration errors are correlated. The result is an envelope under the assumption that each true value lies within its declared range. A missing source bound yields an unknown result bound. The method does not convert any D02 standard deviation into an absolute bound.

Reconstruction calculations use exact rationals before display. Decimals are rounded to 28 significant digits, with rounding outward from the bounds. The weighted PCS and its bounds use energy and volume on the same time intervals. The ratio envelope may be wide because the numerator and denominator share inputs.

Each missing point is recorded on the mesh with missing or deemed invalid quantities. Volume remains available if only PCS data are missing. A true zero reported remains distinct from an absent interval. The integral energy over the window requires full coverage. The subtotal of covered intervals and their durations remains available even when the total is indeterminate. The method applies to offline validation counts. [Acceptance Test E04 and comparisons](../../testing/comptage-e04.md)
