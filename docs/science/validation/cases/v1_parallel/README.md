# Conduites en parallèle

La conductance de chaque branche est inversement proportionnelle à la racine carrée de sa résistance. Les deux pressions aval doivent coïncider.

Niveau V1. Les grandeurs et les unités de chaque point figurent dans [le cas](case.json). La [sortie indépendante](oracle.json) contient la version de l’outil et le SHA-256 du cas. Les couples de tolérances (absolue, relative) utilisés dans cette fiche sont (0, 1e-08).

```sh
back/oracles/run.sh analytical v1_parallel --generated-on 2026-12-04
```
