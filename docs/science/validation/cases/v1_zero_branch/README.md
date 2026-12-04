# Branche sans soutirage

La branche morte porte exactement zéro débit et conserve la pression du nœud de raccordement. Le débit nul possède une tolérance absolue.

Niveau V1. Les grandeurs et les unités de chaque point figurent dans [le cas](case.json). La [sortie indépendante](oracle.json) contient la version de l’outil et le SHA-256 du cas. Les couples de tolérances (absolue, relative) utilisés dans cette fiche sont (0, 1e-08), (1e-10, 1e-08).

```sh
back/oracles/run.sh analytical v1_zero_branch --generated-on 2026-12-04
```
