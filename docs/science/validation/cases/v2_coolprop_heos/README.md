# Propriétés du gaz dans CoolProp HEOS

La grille porte sur le méthane, l’hydrogène et un mélange. CoolProp calcule les propriétés thermodynamiques au point pression-température. La viscosité est fournie pour les corps purs.

Niveau V2. Les grandeurs et les unités de chaque point figurent dans [le cas](case.json). La [sortie indépendante](oracle.json) contient la version de l’outil et le SHA-256 du cas. Les couples de tolérances (absolue, relative) utilisés dans cette fiche sont (0, 0.001).

```sh
back/oracles/run.sh coolprop v2_coolprop_heos --generated-on 2026-12-04
```
