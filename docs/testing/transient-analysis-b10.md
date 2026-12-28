# Acceptance test B10 for transient results analysis

On **Transient Study**, launch a calculation or open an archived result. The **Results Analysis** panel links the object and the time between its tabs. Clicking on a constraint selects the corresponding object and time. When an extremum appears before output reduction, its origin remains visible and the interface waits for a detailed output at that instant before displaying its values. The station margins on all accepted steps reproduce the decisions and units from engine B06.

- **XY Curves** plot the available couples at the only published outputs. For volumetric flow rate, the reference conditions follow the stamp.
- **Path profile** displays the nodal values published along a topological path. The distance accumulates the lengths of the pipes. Organs with zero length may share an abscissa.
- **Temporal map** uses the coordinates of the calculated revision when complete or a topological arrangement. Colors indicate availability and overloads detected at the nodes.
- **Table and groups** allows selection of objects and columns. The CSV includes numbers with their available precision, the time, the execution identifier, and the revision fingerprint. An empty cell represents unavailable data.
- **Machine trajectory** plots the actual volumetric flow rate at suction and the adiabatic mass work of the published points. Declared characteristics and limits are shown when they exist in the calculated revision. Polynomial curves are restricted to the displayed flow interval. The engine margins carry constraint decisions.
- **Export comparative report** preserves the summaries of both variants, available source conditions, and event diagnostics.

The enclosure, deadline, and tolerance of each available trigger originate from the result. The sampled status bounds monitoring to numerical observations. An unresolved interval remains visible when the hydraulic calculation converges. Previous results carry the availability as published. Analysis may use the topology of a replayed study folder or the network still available at the calculated revision.

## Execution

Start a front and an API v2 acceptance test with contracts B04 and B06, along with a disposable base, then use the command below.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-b10-browser.cjs
```

The reference case restores an imposed pressure that decreases from 50 to 49 bar absolute over 400 s. A crossing of 49.5 bar absolute is expected at 200 s. The test initiates a converged hydraulic calculation whose tight localization tolerance leaves an unresolved interval, and a second calculation whose monitoring remains sampled. It verifies the same output for flow and re-read, the absence of detail at an unpublished time instant, the link between the downstream node overshoot and the path, as well as the consistency of data between the solver, the CSV table, and the comparative report. The acceptance test also checks the minimum delivered flow rate B06 outside publication and the presence of the detailed machine point at 120 s.
