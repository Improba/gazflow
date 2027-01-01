# What a saved pressure curve can show

The **Résolution du calcul** section appears in the transient result and
in both summaries of a comparison. It reads the saved run, independent of
the current form. Check the calculation status and the last accepted time
first. A stream interruption leaves the final status unknown. Look up the
run in the archives before retrying. A solver stop limits any observations
to the accepted portion of the study.

## Read the evidence

- The solver stamp gives the global step ceiling. The optional mesh record
  gives the maximum cell length and whether it was inferred. For a live
  run the launch ticket carries this mesh when available. Batch and saved
  runs use the mesh in the result. Neither setting measures the resolution
  actually achieved everywhere.
- When every accepted step is present in chronological order, the panel
  shows the longest accepted step and its start time. The first interval
  starts at the initial time in the balance. With reduced output, the panel
  counts omitted endpoints instead. Hourly output alone says nothing about
  the internal step size.
- The balance gives the network minimum and maximum nodal pressure over
  accepted endpoints, excluding the initial state. For each unpublished
  extremum the panel compares its pressure with the published range **at
  that node**. A positive gap identifies an excursion outside that range.
  The panel needs complete nodal coverage and finite values at the node.
  It cannot recover every local peak, infer an error bound or detect a peak
  between accepted steps.
- Conditional monitoring can remain unresolved after convergence. Inspect
  the earliest flagged interval, then check all reported intervals and
  reasons in [Results Analysis](transient-analysis-b10.md).

To examine a rapid manoeuvre, keep the same imposed times and compare a
second run with a [local step ceiling](../architecture/refinement71.md).
Check mesh compatibility before shortening the step. In the
[API](../architecture/api-v2.md), keeping `output_times_s` and selecting
`output_mode: "all_steps"` retains all accepted endpoints. Clearing the
output count in the form can also change the imposed times. Separate that
effect from a change of solver settings.

## Reproduce the software checks

From the repository root, run the focused tests in Docker.

```sh
docker compose run --rm --no-deps front npm run test -- \
  src/utils/transientComparison.spec.ts src/utils/transientAnalysis.spec.ts \
  src/services/apiV2.spec.ts src/services/transientStream.spec.ts --maxWorkers=1
```

The [stream tests](../../front/src/services/transientStream.spec.ts) cover
contradictory terminal frames, duplicate and out-of-order progress,
an interruption in the handler, and an accepted horizon extending
beyond the last published output. The API can omit the step count in
earlier records.

The [synthetic test](../../front/src/utils/transientComparison.spec.ts)
publishes two of four accepted endpoints. At node `aval`, the maximum of
5,000,012 Pa exceeds its published maximum by 12 Pa. Another node reaches
5,000,011 Pa in the outputs. A network-wide comparison would give only
1 Pa. The tests also cover ties, missing values, partial runs, an unknown
stream outcome, old summaries and unresolved monitoring. These are checks
of the display logic. The [rapid manoeuvre study](../science/validation/precision80/README.md)
uses independently solved histories to assess numerical resolution.
