# Colonne hydrostatique

Une conduite gravit une dénivelée sans débit. L’équilibre du gaz parfait isotherme donne p₂ = p₁ exp[−g(z₂−z₁)/(RₛT)]. La pression est comparée à 10⁻⁸ relatif. Le débit de référence nul est vérifié exactement. [Entrée](case.json) · [Solution analytique](oracle.json)

```sh
back/oracles/run.sh analytical v1_hydrostatic_column --generated-on 2026-12-04
```
