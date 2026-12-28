# C02 · Independent transport benchmark with bounded memory

The benchmark tracks two constituents and specific enthalpy in mass coordinate. The conditions are established and the flows are known. The three methods are: tracking without reduction, merging adjacent parcels into fixed molar fraction classes, and conservative remapping at equal mass cells. The remapping exactly integrates overlaps and transports the average into each cell. [Dukowicz and Baumgardner, conservative remapping](https://data.coaps.fsu.edu/eric_pub/OCP5930/Papers/Remapping.pdf) · [Comparison of Eulerian and Lagrangian approaches for gas](https://www.sciencedirect.com/science/article/pii/S187551001830129X)

## References fixed prior to the test

| Case | Reference and threshold retained |
|---|---|
| 80% molar hydrogen front | In 96 kg of CH₄, at 1 kg/s, the first H₂ flow is observed on the 97th second interval. Passage tolerance of 50 %: one second. Between the first intervals at 10 % and 90 % of amplitude, no more than one second. |
| Inversion | After the entry of 25 kg of the new mixture, the flow is reversed to 1 kg/s, with CH₄ at the other end. The first 25 kg withdrawn contain the entire amount of H₂ introduced. Mass tolerance of H₂: 0.02 kg before and after the front return. |
| Mixture and enthalpy | 8 mol/s of CH₄ and 2 mol/s of H₂ yield 20% molar hydrogen. Specific enthalpies of 200 and 500 kJ/kg at the junction are weighted by their mass flow rates. The plateaus maintain 0.001 in molar fraction and 50 J/kg. |
| Front near a boundary | Acceptance tests at 20.49% and 20.51% molar hydrogen surround a threshold of 20.50%. The merging of the two parcels must be rejected even if it would fit within a class of width 0.01. |
| Doubled horizons | An inlet of 1 kg/s into a pipe without withdrawal alternates two acceptance tests of the same class above the protected threshold. Report the number of parcels and the JSON size of the sole material state after 128, 256, and 512 seconds. The 24-parcel limit is identical for both bounded-memory methods. |

The accumulated flow and inventory residual is bounded by 10⁻¹⁰ times the mass scale, constituent mass, or measured energy scale. The JSON size measures the volume of the serialized state. It does not measure the resident memory of the solver.

```sh
python3 docs/science/validation/transient/c02-quality-memory/compare.py
```

## Comparison results

| Method | Time points at 10%, 50%, 90% (seconds) | Missing H₂ mass at the returned/relaxed flow (kg) | Work packages at 128, 256, 512 s |
|---|---:|---:|---:|
| Work packages without reduction | 97 / 97 / 97 | 0 / 0 | 129 / 257 / 513 |
| Work packages reduced by classes | 97 / 97 / 97 | 0 / 0 | 2 / 2 / 2 |
| Remapping to fixed mass | 69 / 84 / 107 | 1.6207 / 1.2970 | 24 / 24 / 24 |

The three methods close the balance and recover the mixture and its stage enthalpy. The remapping spreads the front over 38 s and shifts the half-amplitude passage by 13 s. It is rejected by the shape and passage thresholds of the benchmark. In serialized memory, the exact work packages increase from 7,727 to 15, 407 then to 30,767 bytes. The fusion size remains between 113 and 115 bytes and the remapping between 2,092 and 2,121 bytes. These sizes measure the benchmark model, whose representation is intentionally independent of GazFlow.

## Policy adopted in the engine

The transient option `parcel_reduction` is optional. Without it, previous calculations retain their rules and input fingerprint. With it, transport attempts to merge the input work package with its neighbor when both are in the same fixed class for each molar fraction and on the same side of each protected threshold. The merge preserves the mass and moles of each constituent. In thermodynamics, it also preserves `m(h + gz)`, retrieves temperature via EOS inversion, and maintains the engine's temperature filter. Both flow directions apply the same rule.

Classes have their bounds anchored at zero. A mole-weighted average remains within the intersection of classes and half-intervals around the thresholds. This point is rechecked after calculation to exclude crossing a bound due to rounding. The transport of gases using global quantities preserves the moles of their pseudo-constituents. A species threshold, whose composition is not identifiable in this mode, is rejected.

The ceiling applies to each active material stream. Without an admissible merge, integration signals the pipe and capacity reached. It does not modify the state prior to this test. The reduction policy is saved with the work packages and remains active upon restart. A prior history is read without a new policy. An explicit activation on a history already too voluminous is rejected without truncation.

```json
{
  "parcel_reduction": {
    "max_parcels_per_pipe": 24,
    "mole_fraction_bin_width": 0.01,
    "protected_mole_fractions": {"hydrogen": [0.205]}
  }
}
```

The control of a precise limit requires it to be declared. Internal variations within the same class may be smoothed. The lot size ceiling does not constrain the number of steps preserved in the result nor the hydraulic allocations. The sizes below are those of the material history serialized by GazFlow, network fields and policy included.

| Time horizon (s) | Historical lots | Historical bytes | Reduced lots | Reduced bytes |
|---:|---:|---:|---:|---:|
| 128 | 129 | 16 004 | 2 | 663 |
| 256 | 257 | 31 620 | 2 | 663 |
| 512 | 513 | 62 852 | 2 | 663 |

The reference test for the day GasLib-4197 remains independent. These figures neither imply a sufficient upper bound nor the cost per time step at this scale.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_transport --test transient_thermal_transport
docker compose run --rm --no-deps back cargo test --locked -p gazflow-server \
  --test api_v2 api_exposes_calculated_temperature_quality_and_heating_power
```
