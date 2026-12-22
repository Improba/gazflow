# R21 · Le débit local explique-t-il les retards thermiques ?

Protocole du 22 décembre 2026 fixé avant les calculs à coefficient
variable. Les [lectures](../branches50/lectures.csv), les [résultats à h
fixe](../branches50/thermique.md) et la [sensibilité à la
contraction](../branches51/README.md) sont connus.

## Un seul changement physique

Conserver le [banc de référence](../branches50/methode.md), en particulier
Cc = 0,80, Darcy = 0,03, air parfait à 591 kPa et 288 K, ouverture
instantanée. Conserver la [paroi maintenue à 288 K et son intégration
locale](../branches50/thermique.md). Remplacer h uniforme par h = k Nu / D
dans chaque cellule à chaque pas, après freinage. Aucun réglage d’après
les dates. Les mesures ne sont pas des entrées du banc.

- [Munkejord et al., prépublication de 2021, § 3.2.3, p. 14,
  équations 10, 12 et 13](https://www.pvv.org/~stm/dring/depress-mix-exp.pdf#page=14).
  Reprendre la corrélation interne monophasique seule. Pour
  Re = |ρu| D / μ, Nu = 3,66 jusqu’à 2 300 puis interpolation linéaire
  jusqu’à la valeur de Dittus-Boelter à 3 000. Dès 3 000, Nu =
  0,023 Re^0,8 Pr^b, avec b = 0,4 si T ≤ 288 K, 0,3 sinon.
- [Table A-9, air à 15 °C et 1 atm](https://www.me.psu.edu/cimbala/me433/Links/Table_A_9_CC_Properties_of_Air.pdf#page=1).
  Figer μ = 1,802 × 10⁻⁵ Pa s et k = 0,02476 W/(m K) près de l’état
  initial. Recalculer Pr = μ cp / k avec cp = 1 004,5 J/(kg K) du banc.
- [Domaine turbulent usuel, BYU, § 8.5](https://www.et.byu.edu/~vps/ME340/TABLES/8.5.pdf#page=1).
  Distinguer à chaque pas les contributions à la somme des chaleurs en
  valeur absolue pour Re < 2 300, 2 300 à moins de 3 000, 3 000 à moins
  de 10 000 (extrapolation turbulente), puis au moins 10 000. Séparer
  tronc et ensemble des bras. Conserver les maxima de Re et de h et les
  chaleurs signées pour les bilans. Ces diagnostics ne prouvent ni un
  écoulement établi ni une corrélation applicable au front.

## Critères inchangés

Appliquer le [protocole initial](../branches50/protocole.md) aux 36 cas.
Comparer séparément les 12 dates au point 6 et les 12 dates spatiales,
les 9 dates du petit orifice et les 15 autres. Compter les accords à
±0,20 s sur la grille fine, les passages manquants (échecs), les erreurs
absolues réduites par rapport à l’adiabatique à Cc = 0,80, les écarts
entre grilles successives, tout dépassement de 0,05 s sur la dernière
paire et tout changement de décision. Contrôler aussi les quatre
différences au point 6 entre bras de 5,5 m et témoin à ±0,40 s.
La correction ne suffit que si toutes les dates et différences sont
dans les plages et si les contrôles numériques passent.

Refuser un état hors domaine du banc ou un CFL supérieur à 0,5.
Exiger à l’arrêt des résidus relatifs de masse et d’énergie totale
au plus égaux à 10⁻⁹ pour tout le réseau et pour chaque bras, avec
chaleur signée retranchée du stock final augmenté du rejet.
Garder les désaccords. Conserver le refus métier R21 dans tous les cas.
