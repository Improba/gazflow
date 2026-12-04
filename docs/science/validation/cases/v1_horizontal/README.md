# Conduite horizontale

La conservation fixe le débit. À gravité nulle, la différence de pression au carré suit la perte de Darcy intégrée.

Niveau V1. Les grandeurs et les unités de chaque point figurent dans [le cas](case.json). La [sortie indépendante](oracle.json) contient la version de l’outil et le SHA-256 du cas. Les couples de tolérances (absolue, relative) utilisés dans cette fiche sont (0, 1e-08).

```sh
back/oracles/run.sh analytical v1_horizontal --generated-on 2026-12-04
```
