# GazFlow v2 in compression on complete networks

Service studies use complete public .net/.cs networks and separately document their boundary conditions. The synthetic ideal gas uses a published normal density of 0.785 kg/m³ at 273.15 K and 101 325 Pa, a line and ambient temperature of 288.15 K, and a specific heat ratio of 1.3. The study declares a mass-based PCI of 50 MJ/kg for gas-driven operations. The solver starts cold. Controls are applied to network nodes, machine margins, active control, and mass balance after fuel consumption. [Public GasLib Archives](https://gaslib.zib.de/testData.html) · [Conventions](../../model/00-conventions.md)

## GasLib-11

We retain the 11 nodes, eight pipes, two stations, and the valve `V01_N01_N03`, which remains open. From acceptable points on both maps and Weymouth flow laws, we select the five terminal flows from the boundary file, then round them to the nearest milligram per second (kg/s). The input `entry01` provides the complementary flow calculated at an imposed pressure of 6 MPa. Both stations use configuration `1`, with speeds set at 4,100 and 5,500 rpm, respectively. The conditions are derived from a synthetic study based on the public network. The distributed scenario `GasLib_11_scenario`, tested at 5 MPa on `entry01` and reporting a ratio of 1.15 for both stations, closes the equations but both pumping margins are negative, at −38,307 and −30,701 J/kg.

| Station | Suction, Pa abs. | Discharge, Pa abs. | Inlet flow rate, kg/s | Shaft power, W | Fuel, kg/s | Pumping margin, J/kg |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `CS01_entry03_N01` | 5 700 000.80 | 6 673 847.34 | 113.025191 | 3 018 988 | 0.250949 | +2 782.40 |
| `CS02_N04_N05` | 4 099 981.40 | 5 638 336.17 | 105.387242 | 5 784 840 | 0.389242 | +1 602.56 |

The worst raw residual is −27 804.13 Pa² on the momentum quantity of `pipe07_N05_exit02[1]`, amounting to 7.723e-10 dimensionless after eight iterations. The relative mass balance is 2.743e-14. The two distinct fuel taps are the suction nodes. The net positive terminal flow rate is 0,640191392 kg/s and corresponds to total consumption. [Reproducible input GasLib-11](gaslib11-service.json)

## GasLib-24

The 24 nodes, 19 pipes, three stations, the resistance, the connection, and the regulator remain in the network. A pressure of 4 550 000 Pa is imposed at `entry01`, and the published withdrawals from `exit03` and `exit04` are increased by 21%. The other terminal flow rates remain unchanged except for the injection at `entry01`, which is calculated. The CS1 and CS2 controls use configuration `1`. CS1 requests 7 050 rpm on Comp11 and sets Comp13 to 7 050 rpm to determine flow distribution. CS2 requests 3 550 rpm. CS3 uses configuration `4` with T_CS3_M3 set at 3 450 rpm.

The regulator CV01 is set to 3 622 000 Pa to maintain `exit02` at its lower bound of 35 bar absolute. The reference pressure drop has the same flow rate as the nominal value of `exit02`, 21,8055556 kg/s. CV01 and L16 constitute the only path to this withdrawal. At the calculated point, the pressure drop across CV01 ports is 917 431.16 Pa, below the 1 MPa limit, and the pressure at `exit02` is 3 494 410.71 Pa. With `entry01` at 5 300 000 Pa and CV01 at 3 550 000 Pa, a candidate flow rate 1.32 times that of `exit03` and `exit04` closes the station equations and pushes CV01 beyond its limit, with a pressure drop of 1 918 293 Pa. The two published thresholds are controlled during replay.

| Station | Suction, Pa abs. | Discharge, Pa abs. | Inlet flow rate, kg/s | Total shaft power, W | Fuel, kg/s | Active equation |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `CS1` | 4 526 788.15 | 4 858 790.54 | 130.469767 | 1 991 374 | 0.263960 | Stalling of Comp13 |
| `CS2` | 4 428 814.20 | 4 625 543.49 | 86.594695 | 1 250 229 | 0.162511 | Speed setpoint |
| `CS3` | 4 528 777.18 | 4 856 235.26 | 64.626628 | 996 741 | 0.162420 | Speed setpoint |

Comp11 reaches 6 636.34 rpm when Comp13 reaches its stalling margin of zero. The worst raw residual is +0.01135 Pa² on `L14[1]`, amounting to 5.484e-16 dimensionless after eight iterations. The relative mass balance is 1.010e-16. The terminals provide a net flow rate of 0,588891441 kg/s, equal to total consumption. [Reproducible input GasLib-24](gaslib24-service.json)

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io \
  --test l5c_gaslib_service -- --nocapture
```
