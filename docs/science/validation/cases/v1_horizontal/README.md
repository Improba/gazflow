# Horizontal pipe

Mass conservation fixes the flow rate. At zero gravity, the square of pressure difference follows the integrated Darcy head loss.

Level V1. The values and units of each point are listed in [the case](case.json). The [independent output](oracle.json) contains the tool version and the SHA-256 hash of the case. The absolute and relative tolerance pairs used in this sheet are (0, 1e-08).

```sh
back/oracles/run.sh analytical v1_horizontal --generated-on 2026-12-04
```
