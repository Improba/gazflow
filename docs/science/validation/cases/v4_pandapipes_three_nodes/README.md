# Three-node pandapipes network

The two pipe sections carry 10 and 8 kg/s. The analytical reference uses the Nikuradse gas closure from pandapipes 0.12.0, with its 64/Re term, and the same isothermal EOS.

Level V4. The quantities and units for each point are listed in [the case](case.json). The [independent output](oracle.json) contains the tool version and the SHA-256 of the case. The absolute and relative tolerance pairs used in this sheet are (0, 0.001).

The oracle check compares five values. The three pressures and two flow rates correspond to the analytical solution with the precision of the published JSON values. [Analytical solution](analytic.json)

```sh
back/oracles/run.sh pandapipes v4_pandapipes_three_nodes --generated-on 2026-12-04
```
