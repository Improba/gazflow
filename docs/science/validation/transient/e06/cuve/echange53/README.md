# Cuves d’air avec échange thermique fini

Sur les 96 lectures de Dutton et Coverdill, une paroi maintenue à la
température initiale du gaz réduit certains écarts de pression. Le
scénario à h = 100 W/(m²·K) donne la plus faible erreur absolue moyenne
des cinq courbes sur chaque décharge. À h = 10 W/(m²·K), la courbe
rencontre davantage de rectangles d’incertitude publiés. Le choix dépend
donc de la métrique. Les trois valeurs de h sont des hypothèses
exploratoires fixées avant calcul. [Protocole](protocole.md) · [Mesures CLI](mesures.json) · [Dutton et Coverdill, figure 4](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7)

## Pressions

Les erreurs portent sur P = p/p₀. Le biais est la moyenne des erreurs
signées, calcul moins lecture. Les colonnes de droite comptent les
rectangles rencontrés sur 48, avec les marges publiées puis après ajout
de la marge de lecture graphique.

| Décharge | Hypothèse | Biais | Erreur absolue moyenne | Maximum absolu | Publiés | Élargis |
|---|---|---:|---:|---:|---:|---:|
| Rapide | Adiabatique | −0,01245 | 0,01297 | 0,02266 | 46 | 48 |
| Rapide | Isotherme | +0,04110 | 0,04110 | 0,08002 | 18 | 22 |
| Rapide | h = 1 | −0,01222 | 0,01275 | 0,02249 | 47 | 48 |
| Rapide | h = 10 | −0,01011 | 0,01074 | 0,02096 | 48 | 48 |
| Rapide | h = 100 | +0,00561 | 0,00970 | 0,01703 | 37 | 48 |
| Lente | Adiabatique | −0,05544 | 0,05544 | 0,09307 | 13 | 14 |
| Lente | Isotherme | −0,00347 | 0,01667 | 0,03476 | 34 | 45 |
| Lente | h = 1 | −0,04553 | 0,04554 | 0,08247 | 14 | 17 |
| Lente | h = 10 | −0,01992 | 0,01992 | 0,03472 | 47 | 48 |
| Lente | h = 100 | −0,00617 | 0,01341 | 0,02160 | 36 | 47 |

Sur la décharge rapide, la limite adiabatique rencontre déjà tous les
rectangles élargis. Sur la décharge lente, h = 10 fait passer leur nombre
de 45 avec la limite isotherme à 48, tandis que son erreur absolue moyenne
augmente. La marge en temps couvre un plus grand écart en pression là où
la courbe est plus pentue. Le biais signé moyen de l’isotherme reste plus faible
en valeur absolue que celui des trois scénarios à échange fini sur le
cas lent.

Les volumes et diamètres de col changent simultanément. La conductance
réelle et la température de paroi en cours d’essai ne sont pas connues,
et les thermocouples renseignent qualitativement sur l’évolution du gaz. Ces deux décharges
ne permettent pas d’identifier la conductance, de valider la température
ou de qualifier une installation. [Dispositif expérimental](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=5) · [Domaine E06](../../README.md)

## Contrôles de lecture

Sur les dix courbes, les grilles de 121 points aux horizons τ = 6 et
τ = 5,25 donnent au plus 0,000208 d’écart en P aux centres et aux bords
des rectangles. Les 30 comparaisons par grille aux centres prédéfinis
donnent des écarts maximaux de 0,000201 pour la première grille et
0,000292 pour la seconde par rapport au dernier point d’un appel à la
date visée. Les lectures terminales tranchent aussi les intersections
ambiguës à la résolution de la grille. Les deux limites reproduisent
les décomptes de la [campagne initiale](../comparaison.json) et leurs
pressions interpolées en restent à moins de 0,000170.

Le rejeu CLI valide le nombre et les dates des sorties ainsi que les
contrôles de masse, de pression, de température et de chaleur du
protocole. La date d’égalisation de la série à échange fini reste
`null` pour les six scénarios de paroi, conformément à l’approche
asymptotique du modèle.

## Reproduire

Depuis la racine du dépôt, après compilation du binaire backend dans
le volume partagé de Compose.

```sh
D=docs/science/validation/transient/e06/cuve/echange53
python3 -B -m unittest discover -s "$D"
docker compose run --rm --no-deps -T back \
  python3 -B "/app/$D/verifier.py" target/debug/gazflow-back --check
```

Le test de rejeu vérifie les décomptes exacts et les valeurs numériques
de l’archive à 10⁻⁶ près. La commande sans `--check` écrit un nouveau
résultat JSON sur sa sortie standard.
