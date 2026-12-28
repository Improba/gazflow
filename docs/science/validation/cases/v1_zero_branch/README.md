# Branch without suction

The dead branch carries exactly zero flow rate and maintains the pressure of the connected node. Zero flow has an absolute tolerance.

Level V1. The magnitudes and units of each point are listed in [the case](case.json). The [independent output](oracle.json) contains the tool version and the SHA-256 of the case. The absolute and relative tolerance pairs used in this section are (0, 1e-08), (1e-10, 1e-08).

```sh
back/oracles/run.sh analytical v1_zero_branch --generated-on 2026-12-04
```
