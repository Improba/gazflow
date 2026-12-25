# Coût de la journée pilotée sur 4 197 nœuds

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Le transport occupe **75,38 %** des 183,30 s d’intégration.
Le mélange aux nœuds et le déplacement des parcelles représentent ensemble
66,86 % de la journée. Les 20 rejets proviennent tous d’un changement
de mode. Leurs tentatives cumulent **8,62 s**, soit
4,71 % de l’intégration. Les reprises acceptées sont comptées séparément.

| Opération | Appels | Total (s) | Dont rejets (s) |
|---|---:|---:|---:|
| Tentatives | 345 | 181,11 | 8,62 |
| Transport | 345 | 138,18 | 5,98 |
| Mélange aux nœuds | 58 142 | 79,28 | 3,35 |
| Résolutions linéaires du mélange | 639 562 | 12,15 | 0,51 |
| Factorisations numériques du mélange | 995 | 0,21 | 0,01 |
| Déplacement des parcelles | 57 147 | 43,28 | 1,77 |
| Newton hydraulique | 670 | 20,41 | 1,15 |
| Assemblages de Newton | 4 867 | 8,82 | 0,54 |
| Factorisations numériques de Newton | 2 695 | 8,50 | 0,44 |
| Résolutions linéaires de Newton | 2 695 | 0,65 | 0,03 |

Les lignes se recouvrent. Le mélange inclut onze résolutions par appel
et réutilise les facteurs à débits fixes. Les 670 appels de Newton incluent
les assemblages, factorisations et résolutions hydrauliques. Les durées de
rejet mesurent le travail effectué, sans préjuger du gain réalisable.

Le calcul instrumenté reprend le [parcours ordonné des colonnes](../colonnes45/README.md)
et le [pilotage](../pilotage42/README.md) du réseau modifié. Les 325 fins
de pas et l’empreinte publique concordent. Les 39 dérogations d’origine
demeurent. Cette mesure unique sous Docker à deux CPU partagés sert à
choisir les opérations à optimiser. La charge et les sondes influencent
les temps.

[Rapport par catégorie](rapport.json) · [Reproduction et périmètre des chronomètres](reproduction.md)
