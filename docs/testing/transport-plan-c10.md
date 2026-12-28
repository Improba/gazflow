# Acceptance test C10 for the J/J+1 plan

Each variant is replayed via a transient integration from the same dated state. Days are defined in civil hours within the selected time zone. Profiles and commands follow the physical timeline in elapsed seconds. The state must be exactly dated at the beginning of day J.

## Inputs and documentation

- **Dated initial state** loads a JSON file `gazflow-plan-initial/v1`. It contains `schema_version`, `network_sha256`, `time_utc`, `source`, `initial`, and `model`. The model includes a pre-tuning or explicit options `model_options`, `solver_options`, and `closure`. With `initial.method: supplied`, all nodal pressures and the profile of each pipe on the solver mesh are provided, along with boundary conditions. With `initial.method: steady`, the solver reconstructs the state at the declared instant from `initial.conditions`. This second option is required for constituent tracking and valuation that depends on it.
- **Nominations J, J+1, or re-nominations** load a JSON file `gazflow-plan-nomination/v1`. It contains `schema_version`, `id`, `source`, `from_utc`, `until_utc`, and `mass_profiles_kg_s`. Each key of the last map is a node. Its values are points `{time_s, value}`, with the first point at zero. Flows are positive at injection points. Nominations take precedence over node forecasts they designate. The imposed flows at the start of day J must match those in the dated state.
- **Dated withdrawal forecast** completes the withdrawal data in the `gazflow-plan-forecast/d03-v1` format described below. It covers both physical days without gaps. The documentation retains the time slots, method, units, allocation, PCS, and declared reception dates.
- **Project folder** stores inputs, cuts, references, and variants in `gazflow-transport-dossier/v1` format. The computed folder also retains queued requests, identifiers, and fingerprints B11, as well as terminal reports, including delivery audits and value assessment C09 when available. Reopening requires the original network at the declared revision. Queuing rejects a different revision. Re-reading verifies the server-published request fingerprint.

A renomination takes effect at the cut. Only its declared points are modified during its window, and the reference profile resumes at its end. Variants preserve past commands, the initial state, and the common output grid that includes the cut. An unavailability uses a maneuverable component, distinct from a stored pipe. A manual command may use an existing station configuration, shutdown, or diversion. Declared capacities and references to boundaries are checked prior to computation, and then the solver verifies physical constraints.

When an emission is declared, reference nominations must have been issued no later than the start of J and renomination no later than the cut. D08 requires emission and verifies renomination at the decision instant. In C10, a nomination without emission remains accepted, and its documentary precedence remains unknown.

The new C10 calculations link origin to the SHA-256 hash of the plan and selection. When opening a calculated folder, GazFlow reconstructs the queries and checks their consistency with the reference and variants. Imported lines remain marked **To be read again**. Amounts, inventories, and diagnostics recorded in the file are ignored. **Read calculations** queries the service and restores only the values of recovered and verified calculations. **All steps are consistent up to the cut-off** checks outputs, computation times, and hashes of accepted steps, including the cut-off. If a block contains future steps, the interface uses the hash at the end of the cut-off in `output_prefix_sha256` and ignores the future of that block. For an older study, full-block hashes suffice if the cut-off coincides with a block end. Otherwise, detailed information remains readable and inventory and cost deviations are suspended. Use **Replay plans** to generate missing hashes. Historical C10 folders without plan hashes can be read with their raw results. Matching with a C10 result via origin remains declarative from the server side.

## D03 Forecast with fixed emission

The export `scripts/forecast-d03/export_c10.py` reads the fixed ODRÉ exports defined by protocol D03. It fixes the reception limit at **the issuance of the plan** and applies the selected method to each future period. The export logs the availability scenario and the fingerprints of the files that identify the sources and the protocol. The four methods of D03 can be explicitly selected. The export rejects a period without forecast. It does not transfer any calibrated interval to a longer delivery period. The D03 scores relate to the current period forecast and do not qualify the two-day plan. [Protocol D03](forecast-d03/README.md)

Example of an assignment hypothesis at `aval` output. The hash to provide is that of network document v2. The start and end hours are the UTC bounds displayed in the plan reference.

```bash
python3 -B scripts/forecast-d03/export_c10.py /chemin/exports-odre d03-plan.json \
  --id J20251025-d03 --network-sha256 EMPREINTE_SHA256 \
  --issue 2025-10-25T04:00:00Z --start 2025-10-25T04:00:00Z --end 2025-10-27T05:00:00Z \
  --map aval distribution-idf calendar_residual 0.001 55.5
```

Each `--map` declares the outlet node, the series, the method, the share of the series between 0 excluded and 1 included, and the mass energy content at 0 °C in MJ/kg. The shares of a single series do not exceed 1 in total. In this example, 0.1 % of a regional series is assigned to the outlet and 55.5 MJ/kg is declared as the energy content. For each time interval of 3 600 s, the flow rate in kg/s equals the forecasted energy in MWh at PCS 0 °C multiplied by the share and divided by the energy content in MJ/kg, with a negative sign for suction. This conversion imposes a constant flow rate over the time interval. The regional distribution and the value of the energy content must be justified for the actual network.

The exported JSON contains `issued_at_utc`, `network_sha256`, `id`, `source` and `nodes`. Each node comprises `series`, `method`, `allocation_fraction`, `pcs_0c_mj_per_kg` and several `slots` with `start_utc`, `prediction_mwh_pcs_0c` and `last_input_receipt_utc`. At import, the interface rejects any reception issued after emission. Upon freezing, it verifies the revision, the emission at latest at the beginning of J, the continuity of time slots and their coverage over two days. These checks rely on the dates declared in the file. The public evaluation series neither have certified reception times nor nodal values.

## Cost comparison

The final inventory is the value published at the end of day J+1 in a converged calculation. The driving energy is estimated using trapezoidal integration on available observations, with its coverage duration. The C09 valuation uses the integrated source balance provided by the engine on accepted time steps. Electricity and operating costs are declared values over the horizon, distinct from the graphical energy estimation. [Rule C09](../science/validation/transient/c09/README.md)

To value the plan, select initialization `steady` with `model_options.quality: true` and provide `closure.quality` with the molar compositions of the sources. In **Cost Assumptions**, load a file such as the one below. Prices and withdrawal definitions are common to the plan. The charges of this file apply to the reference.

```json
{
  "schema_version": "gazflow-plan-cost/v1",
  "source": "Prix et charges de référence du dossier",
  "delivery_audit": {
    "injection_nodes": ["amont"],
    "delivery_nodes": {"aval": {}}
  },
  "transport_cost": {
    "rule": "source_mass_v1",
    "opening_stock_eur_per_kg": 0.4,
    "purchase_eur_per_kg": {"amont": 0.5},
    "loss_nodes": [],
    "electricity_energy_j": 0,
    "electricity_eur_per_mwh": 75,
    "operating_cost_eur": 1.1
  }
}
```

For each valued scenario, load a **Transport Charges** file. Zeros are explicitly stated, for example for a pipe without electrical driving.

```json
{
  "schema_version": "gazflow-plan-charges/v1",
  "source": "Charges sur J et J+1 de la variante",
  "electricity_energy_j": 0,
  "operating_cost_eur": 4.1
}
```

The table displays the allocated amount, the closing inventory share, mass, PCS energy, and allocated cost per customer. The imposed mass injections and withdrawals must be included in the audit. To display a discrepancy, the interface expects two results at the horizon: the published past result in agreement and the absence of any violation or unresolved interval in the available findings. It verifies prices, delivery bases, and mass and energy delivered per customer between each outlet. Customer withdrawals must also be imposed as mass flow rates and must correspond to each change in setpoint.

Initial inventories must be consistent and closing inventories must be equivalent across plans, both in mass and PCS energy. Each plan must retain at least its initial mass and PCS energy from the starting inventory. The cumulative gross energy balance C04 at the last outlet provides the initial and final PCS energy of the inventory. A discrepancy remains unavailable if the balance is not published or if one of these values is invalid. This control covers the total energy inventory of the network. A cost reduction also requires that no customer bears an increase in allocated cost. After a disruption, a reduction in declared loads requires a time-based ventilation that the current format does not support. When a discrepancy is rejected, the table retains the gross amounts and indicates the reason.

After a plan modification, the table indicates that the displayed results refer to the last calculated dossier. **Replay plans** applies the modifications. **Export the calculated dossier** preserves the version actually replayed.

Quantity comparisons use the relative tolerance `1e-8` with a unit floor. Intervals between outlets are generally one hour and may be shorter during a disruption or at a daily change. Energy tracking does not observe compensated discrepancies within an interval. Valuation C09 is an integral allocation. C11 compares purchases, electricity, and operating expenses across time slots. Table C10 compares the variants entered by the engineer. [Research benchmark C11](../science/validation/planning/c11.md)

## Verification

Start a front and an API v2 acceptance test with queue B11 and a disposable base, then use the command below.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-c10-browser.cjs
```

The first benchmark targets two periods of 25 h followed by 24 h. It initializes a uniform state with zero flow, includes two nominations and synthetic forecasts using structure D03. The acceptance test rejects a future reception, checks the flow derived from the PCS, compares a re-nomination and an unavailability, verifies common outputs until the cut-off, then reopens the case and re-reads the calculations. The second benchmark uses a methane pipe initialized in steady state. Its constant withdrawal of 0.5 kg/s over 49 h results in 88,200 kg delivered. A variant increases operational costs by 3 € for the same service, while the other leaves unavailable charges unchanged. The reverse tests reject rewriting the past in the case file, and then verify that the declared amount C09 remains outside comparison until the original amount is re-read. The calendar tests also cover the case of 23 h.

```bash
python3 -B -m unittest discover -s scripts/forecast-d03 -v
```

In the front container, `npm test -- src/utils/transportPlan.spec.ts src/utils/transportPlanComparison.spec.ts` checks rejections before entry into the queue, a common draining, a constant-mass PCS energy drop, an absent or invalid energy balance, a delivery transfer between customers compensated later, an increased cost for a customer, and consistency of the past. Service tests verify the transition to a selected configuration at the prescribed time and reject an incompatible target or boundary.

## Comparison between the two days

Run the previous acceptance test on the test services with an empty directory. Both exports contain detailed histories. The browser writes files in exclusive creation mode and prints fingerprints to retain.

```bash
export GAZFLOW_C10_EVIDENCE=$(mktemp -d)
node scripts/test-c10-browser.cjs
python3 -B scripts/plan49/audit_c10.py "$GAZFLOW_C10_EVIDENCE"
python3 -B scripts/plan49/contre_epreuves.py "$GAZFLOW_C10_EVIDENCE"
```

The 20 December 2026 occurs with the server and the 6e80ed9 interface; two passes retrieve the same six historical records. Each pass detects fifteen reader alterations. The local 02 h times of the 26 October 2025 start at 00 h and 01 h UTC. The cut at 05 h UTC follows 25 h of calculation.

1. The first plan uses a synthetic forecast in D03 format. A 25 % share of 100 MWh with a gross calorific value (PCS) of 50 MJ/kg gives 0.5 kg/s after the first hour at zero. On J+1, the forecast of 120 MWh would give 0.6 kg/s. Nominations take precedence, with 0.5 kg/s for the reference and 0.7 kg/s after revision. The 25 states published up to and including the cutoff are identical. The 147 flows observed at the end of each hour agree to within 10⁻⁵ kg after multiplication by 3 600 s. This pointwise check does not measure an integral and the different levels of service preclude comparing costs.
2. In another scenario with constant flow, each variant delivers 88,200 kg of methane over 49 hours. Mass is verified at 10⁻⁵ kg per hour, and over the horizon, the inventory remains at 10⁻⁸ relative to a floor of 1 kg. The cost includes the initial inventory at 0.40 €/kg, purchases at 0.50 €/kg, and charges. The two amounts of 45,679.665264 € and 45,682.665264 € agree within 10⁻⁶ €. The third variant remains without a value.
3. The [E04 reader](comptage-e04.md) associates reference volume differences C04 with the volumetric PCS at the node. The bases are 15 °C and 101,325 Pa for dry volume and 0 °C for combustion. The cumulative value of 1,363,664.924207 kWh is recovered within approximately 10⁻⁸ kWh, under a relative tolerance of 10⁻⁸. The same physical properties feed both calculations. Removing the second hour at 02 h prevents the total and the reconciliation for the three variants.

These tests verify internal consistency on synthetic benchmarks. Counting uncertainties are unknown. On the 40-node network, the [49-hour purchase count](../science/validation/planning/plan49.md#purchases-at-the-three-inputs) uses computed flows and fictitious prices. It is read outside the interface. Cost C09 per customer remains unavailable on this network. The [optimization benchmark C11](../science/validation/planning/c11.md) pertains to a different problem.

### Controls outside the browser

The reader aligns each request with the initial state, the model, and the document schedule. It checks convergence at 176,400 s and consistency of the 25 published outputs up to the cut-off across both reference cases. On the first network, it matches the auxiliary valve unavailability with the two events sent to the solver: closure at 91,000 s and opening at 92,000 s. The browser checks the fingerprints of accepted steps up to the cut-off. Exported histories have one observation per hour.

On the validated reference case, the reader reconstructs each cost item of C09 from the origin-based mass balances of C04, declared prices, and load distribution between the customer and the final inventory. The cost items are controlled to within 10⁻⁶ €. The 3 € increase across the entire variant is distributed according to the same rule. The reader's report presents the customer allocation separately from the total study cost.

| Plan | Cost allocated to `aval-c10` (€) | Unit cost (€/MWh PCS) |
|---|---:|---:|
| Reference | 43 706.411574 | 32.050697 |
| Variant with declared loads | 43 709.283091 | 32.052803 |
| Variant with pending loads | Unavailable | Unavailable |

Re-reading the two existing reference cases detects 26 isolated alterations, including a closure before the cut-off, a divergence in a past pressure value, and a falsified customer amount that leaves the total cost unchanged.
