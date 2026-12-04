# Réseau pandapipes à trois nœuds

Les deux tronçons portent 10 et 8 kg/s. La référence analytique utilise la fermeture Nikuradse gaz propre à pandapipes 0.12.0, avec son terme 64/Re, et la même EOS isotherme.

Niveau V4. Les grandeurs et les unités de chaque point figurent dans [le cas](case.json). La [sortie indépendante](oracle.json) contient la version de l’outil et le SHA-256 du cas. Les couples de tolérances (absolue, relative) utilisés dans cette fiche sont (0, 0.001).

Le contrôle de l’oracle compare cinq valeurs. Les trois pressions et les deux débits correspondent à la solution analytique à la précision des valeurs JSON publiées. [Solution analytique](analytic.json)

```sh
back/oracles/run.sh pandapipes v4_pandapipes_three_nodes --generated-on 2026-12-04
```
