# Conduite en régime laminaire

La loi de Poiseuille fournit le facteur de Darcy 64/Re. La génération vérifie que le débit attendu est dans le régime laminaire.

Niveau V1. Les grandeurs et les unités de chaque point figurent dans [le cas](case.json). La [sortie indépendante](oracle.json) contient la version de l’outil et le SHA-256 du cas. Les couples de tolérances (absolue, relative) utilisés dans cette fiche sont (0, 1e-08).

```sh
back/oracles/run.sh analytical v1_laminar --generated-on 2026-12-04
```
