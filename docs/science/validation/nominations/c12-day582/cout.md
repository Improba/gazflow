# Exploratory valuation of the two days C12

The [reader](audit_cost.py) re-reads the maintenance and redistribution logs after acceptance by the [hydraulic audit](audit_day.py). It verifies the logs' fingerprints and their steps, the protocol, the common start, and the maintenance reference recorded in the second audit. The comparison requires 288 time steps of 300 s, mass balance, and identical daily deliveries for each customer. A rejected hydraulic day prevents economic calculation.

The reader multiplies each flow rate and each power at the end of a step by 300 s, following the Euler implicit quadrature of the protocol. It obtains the fuel mass drawn at station 5, the mechanical energy at the shaft, and the input energy from the drive based on PCI. It checks that the difference between flows at the station ports recovers the fuel. The electrical power is zero on this reference case.

The [calculation report](cost.json) preserves both balances and their differences.

<!-- chiffres:energie582 -->
| 24 h quantity | Hold | Redistribution |
|---|---:|---:|
| Delivery (kg) | 32 953 709.328 | 32 953 709.328 |
| Fuel (kg) | 36 173.081 | 36 173.081 |
| Shaft energy (MWh) | 131.558 | 131.558 |
| Energy input on an LHV basis (MWh) | 490.889 | 490.889 |
<!-- fin:energie582 -->

The suction profile changes over twelve hours, and the flow at `source_28` differs by at most 0.249 kg/s at the observed instants. The shaft power deviation remains at most 4.93 × 10⁻⁵ W. The compression quantities are identical to the displayed precision. The gross daily differences are approximately 5.1 × 10⁻⁷ kg for fuel and −7.2 × 10⁻¹¹ MWh for mechanical energy. The economic ranking and operational uncertainty remain undetermined.

At a fictitious and constant price of 0.50 €/kg for all injections, the purchase cost is the incoming mass multiplied by this price. Fuel is already included in purchases. Its share, approximately 18,086.54 € per day, can be read separately. The scenario sets operational expenses to 0 €. Mechanical energy describes the work delivered to the shaft by the gas-driven drive.

Redistribution reduces the simulated purchases by approximately 1.52 × 10⁻⁵ kg and ends with approximately 1.57 × 10⁻⁵ kg less inventory. The apparent reduction in purchase cost amounts to approximately 7.6 × 10⁻⁶ €. For an inventory-constant reconciliation, the account subtracts from the cost the inventory variation valued at the same fictitious price. The net difference is then +2.5 × 10⁻⁷ €. This calculation compares two rejections on a given state, with the same compression setting.

## Re-read.

```sh
lot=docs/science/validation/nominations/c12-day582
evidence=/chemin/vers/les/journaux
python3 -B -m unittest discover -s "$lot" -p test_cost.py
python3 -B "$lot/audit_cost.py" --gas-eur-kg 0.50 \
  "$evidence/hold.jsonl" "$evidence/hold.audit.json" \
  "$evidence/redistribute.jsonl" "$evidence/redistribute.audit.json"
```

The price is required and may be zero. The reader rejects negative or infinite prices. The deviation sign in the redistribution follows the "loss minus retention" rule. The inventory variation is positive when the inventory increases. The `gas_net_of_stock_eur` field holds the reduced expense corresponding to this variation. The `fuel_part_eur` portion is included in this account. An accuracy of 0.001 kg and 0.001 MWh is used for display. Acceptance thresholds remain those defined in the protocol.
