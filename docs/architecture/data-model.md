# Network data model v2

`gazflow_core::network::Network` contains nodes, directed elements and gas data indexed by source ID. The calculation API validates the structure and then accepts explicit `SimulationConditions`. The GasLib v2 reader is available under `gazflow_io::v2::gaslib`.

A GasLib `controlValve` can carry a local outlet setpoint (`pressureSet`) or differential pressure limits. The model stores the former in `Regulator.pressure_set_pa_abs` in absolute Pa and the latter in `differential_bounds_pa` in Pa. The XML schema makes these representations mutually exclusive. [Reference conditions](../science/model/00-conventions.md)

## Topology and boundary conditions

| Object | Main fields |
|---|---|
| `Node` | Stable ID, role of `entry`, `exit` or `interior`, signed elevation in meters, optional WGS84 coordinates, technical pressure and mass flow bounds |
| `Link` | ID, declared orientation `from` → `to` and mass flow bounds |
| `GasSource` | Gas temperature in K, reference density in kg/m³, molar mass in kg/mol, pseudocritical properties, volumetric heating value in J/m³, heat capacity coefficients or declared mole fractions |
| `SimulationConditions` | Prescribed pressures in absolute Pa, signed mass injections in kg/s and declared closed elements |
| `Nomination` | Fixed or bounded flows in source units, pressure and contractual bounds in absolute Pa, incoming gas properties and optional pipe thermal data supplied by the scenario |

Each `Element` variant holds device parameters. `Pipe` contains length, diameter, roughness, maximum pressure and optional thermal conductance. `ShortPipe` and `CheckValve` contain the link. `Valve` can specify a maximum differential. `Resistor` contains either ζ and a diameter or a fixed loss. `Regulator` and `CompressorStation` contain losses, limits and bypass data. `CvValve` contains the Cv coefficient. Stations may include declared machines, drives and configurations.

`Network::validate` checks IDs, references, self-loops, connectivity, geometry and bounds. `Network::validate_simulation` also checks that each component has a prescribed pressure after closing the selected elements. The error identifies the rejected ID and field.

## GasLib mapping

| GasLib field | v2 representation |
|---|---|
| `.net` `height`, `pressureMin`, `pressureMax` | Elevation in m and bounds in absolute Pa |
| `.net` `flowMin`, `flowMax` | Declared values and units in `GasLibNetwork::declared_flow_bounds` |
| `.net` `normDensity`, `molarMass`, `gasTemperature`, `calorificValue` | Reference density, molar mass, inlet temperature, volumetric heating value |
| `.net` `pseudocriticalPressure`, `pseudocriticalTemperature`, `coefficient-{A,B,C}-heatCapacity` | Pseudocritical properties in SI, coefficient triplet following the GasLib convention |
| `.net` `length`, `diameter`, `roughness`, `heatTransferCoefficient`, `pressureMax` | Geometry in m, coefficient in W/(m²·K), limit in absolute Pa |
| `.net` `dragFactor`, `diameter` or `pressureLoss` | Resistance model with dimensionless ζ and flow area, or fixed loss in Pa |
| `.net` `pressureLossIn/Out`, `dragFactorIn/Out`, `diameterIn/Out` | Losses and parameters at each end of an active device |
| `.net` `pressureInMin`, `pressureOutMax`, `pressureDifferentialMin/Max`, `internalBypassRequired` | Absolute limits, differential limits in Pa, declared bypass requirement |
| `.net` `fuelGasVertex`, `gasCoolerExisting`, `gasPreheaterExisting` | Fuel withdrawal node and presence of cooler or preheater |
| `.cs` turbocompressor, reciprocating compressor, drive | Speeds in s⁻¹, suction flow rates in m³/s, heads in J/kg, torques in N·m, volumes in m³, powers in W |
| `.cs` coefficients, points and configurations | Coefficients on their original GasLib basis, measurement points converted to SI, series order and list of units per parallel stage |
| `.scn` `flow`, `power`, `pressure`, `contractPressureMin/Max` | Declared bounds, fixed flow or power if bounds of the same dimension coincide, separate technical and contractual envelopes |
| `.scn` `soilTemperature` and boundary gas properties | Global or per-pipe temperature, nomination-specific source properties |

Dimensional values use the declared units or the published XSD type default when the attribute is omitted. For example, a technical flow in `.net` defaults to `1000m_cube_per_hour`, `flow` in `.scn` defaults to `m_cube_per_s`, and the pressure type uses `barg`. An unknown unit ID raises an error. `ReadOptions::benchmark()` specifies 101,325 Pa as the atmospheric reference for conversion. The `*_with_options` variants accept a local reference from the caller. [GasLib schemas](https://gaslib.zib.de/documentation.html)

`gaslib::load_case` takes explicit `.net`, `.cs` and `.scn` paths. The reader checks IDs for stations, nominated nodes and pipes specified by the scenario against the selected network. Directory order has no effect on selection. `Nomination::to_simulation_conditions` requires a caller-supplied reference pressure and fixed flows at flow-nominated boundaries. A pressure envelope remains a separate constraint.

## Reference flow conversion

`GasLibNetwork::to_mass_flow_network` converts technical bounds and `Nomination::to_mass_flows` converts scenario limits and setpoints. Normal flow conversion uses `ṁ = ρ₀ Q₀` with `Q₀` in m³/s. The reader first looks for an explicit override by ID, then for a local density declared in the scenario or network. For a boundary without a local value, it uses the common density supplied by the caller or, if all sources declare exactly the same density, that common value. Withdrawals become negative and their bounds are reordered accordingly. [Schmidt et al., §2.2.4](https://doi.org/10.3390/data2040040)

A minimal example illustrates the issue encountered on GasLib-4197. Two sources specify 0.80 and 0.90 kg/m³. A scenario prescribes 2 m³/s at the exit. Parsing retains this setpoint and conversion requests a density for `exit.flow`. Supplying `FlowDensities.by_id_kg_m3["exit"] = 0.82` gives an injection of −1.64 kg/s. The same mechanism accepts a caller-supplied common reference density. A power setpoint remains available in its original unit for explicit energy conversion.

See the [map import guide](cartographic-import.md) and [core conventions](../science/model/00-conventions.md).

## Validation cases

`gazflow_io::v2::validation_case` reads and writes `input.network` in a `validation-case/v1` envelope. Passive case networks may omit a node's role. In that case, nodes explicitly listed in `gas_sources` take the `entry` role and the others take `interior`. The case-wide EOS provides the reference for inlet gas declarations. The reader reports an incompatible local EOS or a network field containing data that the model cannot preserve.

`read_simulation` checks the prescribed pressures in `input.boundary_conditions`. `write_network` preserves the boundary conditions, options and comparisons from the supplied document. A GasLib-582 network round trip checks that device and source data survive unchanged.
