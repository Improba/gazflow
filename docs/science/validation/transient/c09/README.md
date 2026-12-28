# C09 Allocation of transport costs

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

The optional rule `source_mass_v1` produces an analytical valuation in EUR over the requested transient horizon. It uses the quantities transported on accepted steps, independently of published steps. The ZIP folder preserves the assumptions and the replay compares the same amounts on the imposed schedule. Prices do not enter the hydraulic condition fingerprint.

## Rule

For each gas lot, the direct value is the sum of the products of its mass by origin and the corresponding mass prices. Any gas already present at the opening uses the explicit price of the opening inventory. Gas purchased during the horizon uses the declared price from its external source.

Outputs are deliveries, declared withdrawals treated as losses, and fuel consumed by stations. The closing inventory remains a separate valuation item. Losses apply to individually modeled and tracked withdrawals. Conservation discrepancies remain visible in the balances and are neither billed nor used to adjust a movement.

Common charges in EUR consist of the direct value of fuel and losses, the declared electricity converted from joules to MWh and multiplied by its price, and the declared operating costs for the horizon. The rule divides this total by the sum of delivered masses and the closing inventory mass. Each delivery and the final inventory receive this common charge in proportion to their mass, in addition to their direct value. The unit cost of a delivery is expressed in EUR/MWh of PCS when its energy is strictly positive. The PCS base is taken from the quality balance presented in the report. Electricity and operating costs are study inputs that must be explicitly provided, even if zero.

The service checks coverage of withdrawals, closure for each origin, and monetary total consistency. Floating-point calculations apply no intermediate rounding. Absolute tolerances are `1e-8` times the maximum of 1 and the reference amount or mass of the control. The temporal margin uses the same factor. An interrupted horizon remains unvalued.

## API v2

To be attached to a request that activates `delivery_audit` and declares covered withdrawal points, including potential losses.

```json
{
  "transport_cost": {
    "rule": "source_mass_v1",
    "opening_stock_eur_per_kg": 0.4,
    "purchase_eur_per_kg": {"A": 0.5, "B": 0.75},
    "loss_nodes": ["loss_meter"],
    "electricity_energy_j": 54000000,
    "electricity_eur_per_mwh": 80,
    "operating_cost_eur": 8.6
  }
}
```

The request is invalid if a price is missing, if a pressure drop point is not followed, or if a quantity or price is negative. The optional result `transport_cost` appears in the batch response, terminal WebSocket frames, and study archives concerned. Its status is `allocated` with a report or `unavailable` with a typed reason, for example `unclassified_withdrawal` if audit does not attribute a withdrawal to a delivery or recognized loss, or `incomplete_horizon` if simulation stops before the requested horizon. Archives and requests without this option do not include this field.

## Evidence

The `reference-c09.xlsx` workbook, delivered separately, uses a 24-hour synthetic balance with two sources, two customers, one declared withdrawal treated as loss, and fuel consumption. Mass, price, and energy assumptions are entered directly into the sheet. Reference values come from formulas within the workbook, recalculated also in LibreOffice Calc. They are compared against Rust with an absolute tolerance of `1e-10` per value.

| Flow | Initial inventory (kg) | Source A (kg) | Source B (kg) | Direct valuation (€) | After allocation (€) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Opening inventory | 100 | 0 | 0 | 40.00 | |
| Purchases | 0 | 120 | 80 | 120.00 | |
| Delivery D1 | 15 | 45 | 20 | 43.50 | 50.292727 |
| Delivery D2 | 25 | 35 | 25 | 46.25 | 53.467273 |
| Fuel | 5 | 8 | 2 | 7.50 | |
| Simulated loss withdrawal | 2 | 3 | 5 | 6.05 | |
| Closing inventory | 53 | 29 | 28 | 56.70 | 66.04 |

The 300 kg available are distributed into 275 kg useful, 15 kg fuel, and 10 kg loss. The 23.35 € common charges include 1.20 € electricity and 8.60 € operation. The sum of allocated amounts, 169.80 €, equals the committed value for initial inventory, purchases, electricity, and operation. The three origin-based balances close before valuation.

The HTTP reference case runs a simulated methane network, verifies the 400 kg delivered, the direct value of 160 €, the common charge of 1.20 €, and compares the integral report in full publication, reduced form, and ZIP replay. The negative test checks the response to a missing withdrawal point, missing or negative price, unbalanced balance, and interrupted horizon.

```sh
python3 docs/science/validation/transient/c09/lire-reference.py \
  /chemin/reference-c09.xlsx \
  --check docs/science/validation/transient/c09/reference-c09.json
```

In the development container of the repository, since `back`, run `cargo test --locked -p gazflow-study --test transport_cost` and `cargo test --locked -p gazflow-server --test api_v2 gas_delivery_audit_survives_sparse_publication_and_replay`.

The synthetic case validates the economic allocation rule on known masses. The HTTP reference validates the connection to integrated time steps. Neither constitutes a field measurement. The cost represents an analytical assignment in EUR over a time horizon. Taxes, regulatory billing, price variations over time, historical pricing for linepacks by lot, and monetary attribution of constituents by source remain outside the scope of the rule.
