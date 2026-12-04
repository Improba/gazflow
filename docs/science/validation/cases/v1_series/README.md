# Conduites en série

Le bilan massique détermine les débits successifs. Les pertes en pression au carré se cumulent entre la source et la sortie.

Niveau V1. Les grandeurs et les unités de chaque point figurent dans [le cas](case.json). La [sortie indépendante](oracle.json) contient la version de l’outil et le SHA-256 du cas. Les couples de tolérances (absolue, relative) utilisés dans cette fiche sont (0, 1e-08).

```sh
back/oracles/run.sh analytical v1_series --generated-on 2026-12-04
```
