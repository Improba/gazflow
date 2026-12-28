# Pipe in laminar flow regime

Poiseuille's law provides the Darcy factor 64/Re. The generation checks that the expected flow rate is within the laminar flow regime.

Level V1. The values and units of each point are listed in [the case](case.json). The [independent output](oracle.json) contains the tool version and the SHA-256 hash of the case. The absolute and relative tolerance pairs used in this sheet are (0, 1e-08).

```sh
back/oracles/run.sh analytical v1_laminar --generated-on 2026-12-04
```
