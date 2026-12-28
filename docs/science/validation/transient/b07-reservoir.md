# B07 · Aggregated reservoir and holding time

The public Rust module `gazflow_core::reservoir` simulates the inventory of an independent reservoir with fixed volume, filled with a single ideal gas perfectly mixed and maintained at constant temperature. It computes the absolute pressure, transferred quantities, unsatisfied flow demands, and the first instant at which a limit is reached. The caller provides successive constant-flow demands. A cut and restart are expressed by demand changes between phases. A [separate benchmark](r05/README.md) studies the coupling between two nodes connected by a resistance with no volume.

## Operating laws and limits

Given the inventory `m` in kg, the volume `V` in m³, the temperature `T` in K, and the specific heat capacity `R` in J/(kg·K), the absolute pressure is equal to `p = mRT/V`. The inventory nodes of the envelope are strictly increasing. The first and last define the operational domain. The lower bound is positive and represents a residual inventory. A pressure threshold can be specified as an equivalent inventory `pV/(RT)`. This ideal model does not represent thermal exchange, the pressure required for transfer, or the behavior of a real gas. [Ideal gas equation of state, NASA Glenn](https://www.nasa.gov/aeronautics/aeronautics-stem/bga/equation-of-state-ideal-gas/)

Injection and withdrawal capacities are non-negative magnitudes interpolated linearly between nodes. Each achieved flow is capped by the considered capacity. At the minimal boundary, withdrawal is limited to the available injection flow if the inventory would decrease. At the maximal boundary, injection is limited to the achieved withdrawal if the inventory would increase. The inventory remains continuous and raw transfers satisfy `Δm = m_injecté − m_soutiré`. Outputs also provide the requested and rejected masses for injection and the unsatisfied withdrawals by difference with achieved transfers.

The first contact is counted as a constraint, including if the positive requested flow equals the capacity and remains fully served. A zero demand does not trigger a flow constraint. An inventory boundary reached is signaled even if the net flow becomes zero. The demands from the phase that reaches the limit determine the simultaneous constraints reported. The absence of a first contact means the calculation did not reach it within the provided time horizon.

## First contact calculation

For a phase, the model cuts each segment of the envelope at the intersections between capacity and demand at each port. Between two such inventory values, the net flow follows `v(m) = v₀ + b(m−m₀)`. For `b = 0`, the duration between `m₀` and the attainable boundary `m₁` is `(m₁−m₀)/v₀`. Otherwise, it is `ln(v(m₁)/v₀)/b` when the velocities have the same sign. A zero or opposite velocity to the target indicates an asymptotic equilibrium before or at this target. The calculation therefore does not announce any crossing based solely on exit instants. The integral of gross flows uses the analytical average of inventory over each segment of the trajectory.

The result provides the calculated instant and an interval for the requested restitution resolution, centered on the calculated instant and bounded by the horizon. A contact already present at the start of a phase carries the instant of that phase. The calculation rejects a resolution smaller than its floating-point representation capacity. The interval localizes the contact for model data. It does not quantify uncertainty on flows, capacities, or pressure law.

## References and checks

The R05 dataset by Castier, Vechot, Soares and Jawad (version 1, January 12, 2020, CC BY 4.0, DOI `10.17632/7vny6sh8j2.1`) describes pressure and temperature series in two initially unbalanced enclosures, filled with air or helium. Both enclosures and the connecting pipe are thermally insulated. Measurements of this coupled transfer are not used to calibrate the envelope nor to validate the isothermal reservoir trajectory. Reference selection is based on metadata and public protocol. No series from this publication are used in the tests. [Mendeley Data Dataset](https://data.mendeley.com/datasets/7vny6sh8j2/1) · [Associated Article](https://doi.org/10.1016/j.psep.2019.11.032)

The R05 benchmark starts with 18,000 kg and has 2 kg/s injected and 5 kg/s demanded. Balance `18 000 − 3t = 7 200` sets the first contact at 3,600 s. With `V = 1 000 m³`, `R = 500 J/(kg·K)` and `T = 300 K`, the expected initial and minimum pressures are 2,700,000 and 1,080,000 Pa absolute, respectively. At 4,000 s, the reference result shows 8,000 kg injected, 18,800 kg withdrawn, 1,200 kg unserved, and 7,200 kg in inventory.

A second case fixes the first contact with the withdrawal limit at 10 000 kg. Beyond this contact, `dm/dt = 2 − m/2000`. After `2000 ln(2)` seconds, the expected inventory reaches 7 000 kg. The other checks cover the cut and restart from equilibrium, the balance of the two flows when they depend on the inventory, high saturation, return to withdrawal, asymptotic approach to a bound, and out-of-domain data.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test reservoir
```

## HTTP usage

The `POST /api/v2/studies/reservoir` route calls the same Rust service as the autonomous calculation. It modifies no network. The result does not create a transient folder, and unserved gas demand does not propagate to a hydraulic node. Phases start at the end of the previous one. Integrated quantities are specific to each phase. The value `first_constraint: null` indicates no contact within the provided horizon.

From the root of the depot, after starting the server, replay the [case R05](reservoir-r05.json).

```sh
curl -fsS -H 'Content-Type: application/json' \
  --data-binary @docs/science/validation/transient/reservoir-r05.json \
  http://localhost:3001/api/v2/studies/reservoir
```

## From calculation to study restart

In **Transient Study**, open **Reservoir Autonomy**, then **Load the reference case R05** and **Perform the integrity check**. The [check in the browser](../../../../scripts/test-reservoir-browser.cjs) uses the local front-end URL in `GAZFLOW_FRONT_URL`. In protected mode, provide the ephemeral edit and read tokens in `GAZFLOW_D06_EDITOR_TOKEN` and `GAZFLOW_D06_READER_TOKEN`. Launch `node scripts/test-reservoir-browser.cjs` with Playwright available.

On December 18, 2026, the work copy and `ce23221` server section reported the first contact at 3 600 s and a delivery failure of 1 200 kg at 4 000 s. Exporting parameters and then reopening reproduces the calculation. The second balanced scenario touches no limit before the end. A numerical capacity overflow results in 400 and removes the previous result. The Read role cannot launch the calculation, even via the direct route which returns 403. This case neither validates the real pressure-inventory curve nor the network coupling.
