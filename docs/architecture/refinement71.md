# Optional transient refinement

The [v2 request](../contracts/openapi-v2.yaml) accepts three independent controls in
the transient request body. They are absent by default. The same fields go inside
`request` in a [local calculation](../testing/calcul-transient.json). In the
transient editor, open **Options avancées**, **Paramètres physiques et numériques**
and **Raffinement local (facultatif)**. Apply or discard pending edits before
running the study. A blank group leaves its option off. The study clock starts
at zero, including on gas days that cross a clock change.

## Time resolution

In the local calculation example, first set `closure.max_cell_length_m` to
1,500 m. The original 5,500 m mesh excludes steps as short as 2.5 s. Add
these fields to `request` and choose `"output_mode": "all_steps"` to see every accepted time.

```json
{
  "post_jump": { "span_s": 10, "max_seconds": 5 },
  "step_windows": [
    { "start_s": 0, "end_s": 10, "max_seconds": 2.5 },
    { "start_s": 30, "end_s": 40, "max_seconds": 5 }
  ]
}
```

With the supplied 60 s GasLib-11 example, the original mesh required an
implicit stage longer than 6.223864905 s at startup. The run with a 2.5 s cap
stopped before the first step. With 1,500 m cells and the settings above,
the CLI accepted 11 steps ending at 2.5, 5, 7.5, 10, 15, 25, 30, 35, 40,
50 and 60 s. These times test the solver controls on a synthetic pressure
profile. The pressure-limit violation at 30 s remains visible.

- `post_jump` caps steps starting during the first `span_s` seconds of the run and after each hydraulic boundary jump. For a delayed conditional action the jump occurs at the action, which can be later than the trigger. A step may end after the span. Approaching a scheduled jump can also constrain the preceding steps.
- `step_windows` contains at most 1,024 ordered, disjoint intervals within the study, each with `0 ≤ start_s < end_s ≤ duration_s`. Adjacent windows can share an endpoint. Their endpoints impose stops. In a window the local ceiling applies from the start inclusive to the end exclusive. With both controls active, the lower ceiling applies.
- Each ceiling must lie between `step_control.min_seconds` and `step_control.max_seconds` inclusive. The solver still applies step-ratio, tolerance and mesh-dependent lower bounds. A valid input can fail during integration. Preserve the status, reason and last accepted time. See the [startup experiments](../science/validation/transient/c05/calcul66/README.md) for a grid on which the tighter cap failed.

For admission, divide each window and each gap by its applicable ceiling in
seconds, round each quotient up and sum. Charge the post-jump ceiling throughout
the study because the timing of conditional actions is unknown. This can reject
a study that would use fewer steps. `GAZFLOW_MAX_STEPS` limits this count before
integration. Additional stops, adaptive reductions and retries can increase
actual work. The original duration and cell limits remain in force.

## Composition resolution

The following example assumes a steady departure with explicit composition
tracking and a duration of at least 60 s.

```json
{
  "parcel_reduction": {
    "max_parcels_per_pipe": 100,
    "mole_fraction_bin_width": 0.001
  },
  "parcel_refinement": {
    "outlet_count": 1,
    "horizon_s": 60,
    "subdivisions": 10
  }
}
```

The initial hydraulic state ranks flowing storage pipes by the absolute pressure
difference times the absolute inlet mass flow. This quantity is a ranking
indicator. It has no interpretation as compressor power. The selection starts
from the outlets of up to `outlet_count` top-ranked pipes and follows initial
flows upstream using stored mass divided by absolute flow as travel time.
It includes the last pipe in full. The horizon is positive and cannot exceed
the study duration. An empty selection or a source with only bulk gas
properties cannot support this request.

The chosen pipes use the original class width divided by `subdivisions`
(an integer of at least two), down to machine epsilon. The parcel capacity,
protected thresholds and delivery audit still apply. The actual identifiers
and divisor appear in `refined_parcels` in the result and final stream frame
after successful selection. Flow reversals can invalidate this fixed ranking.
Compare against uniformly finer classes and refine the time grid separately.
[Work packages 61 to 66](../plans/calculs-61-66.md#results) report numerical
comparisons on specific cases. They provide no field accuracy guarantee.

## Reproducibility

The study package records the requested policy. Replay recomputes the selection
from the steady state. Compare the returned pipe identifiers as well as the
trajectory. The model stamp's `boundaries_sha256` binds the original boundary
digest, the tag `transient_refinement_v1`, the post-jump rule, the ordered
windows and the upstream selection parameters when any is active. Omitting all
three preserves the historical digest. An empty window list is equivalent to
omission. Output filtering alone preserves that digest and all accepted times.

The optional C12 prefix experiment excludes `post_jump`. Its eligibility
checks include the ordered windows and initial transport state. The service
exposes no automatic refinement experiment or internal transport parallelism switch.
The [CLI and HTTP regression tests](../../back/crates/gazflow-server/tests/offline_transient.rs)
compare the published states, model stamps, selection and diagnostics. They test
software behavior. The [branching-junction comparison](../science/validation/transient/independant66/README.md)
separately examines temporal refinement against analytical predictions.
