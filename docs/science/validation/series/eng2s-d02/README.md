# GazFlow R12 · Débit masqué sur un réseau industriel d’air comprimé

Un débit est masqué pendant 867 lignes consécutives du réseau ramifié publié par Yuan et al. La variante principale, avec variations, abaisse l’erreur absolue moyenne de 0,17029 à 0,05849 dans l’unité du classeur, soit 65,7 %. La variante statique atteint 0,05821. Le cas ne permet pas de trancher R12. Le seuil de pointe a été fixé avant le calcul et aucune valeur réservée ne l’atteint. Les 867 lignes ne contiennent que six valeurs distinctes de la cible. Les 720 dernières sont strictement constantes. Les deux intervalles couvrent la totalité de la réserve avec une largeur près de 9,4 fois supérieure à l’étendue observée. [Données publiques et licence](https://zenodo.org/records/13927178) · [Publication EnG2S](https://doi.org/10.1016/j.egyai.2025.100597)

<!-- chiffres:eng2s -->
| Modèle | Erreur absolue moyenne | 95e centile | Erreur maximale | Couverture | Largeur |
| --- | ---: | ---: | ---: | ---: | ---: |
| Maintien de la dernière lecture | 0,17029 | 0,18391 | 0,18391 | | |
| Débits au même rang | 0,05821 | 0,12695 | 0,13398 | 867/867 | 1,73014 |
| Débits et leurs variations | 0,05849 | 0,12720 | 0,14083 | 867/867 | 1,73240 |
<!-- fin:eng2s -->

Le modèle n’utilise que G5, G6 et G7 du classeur de débits pour estimer G2. Il ne voit aucune valeur de G2 à compter du rang 3 466. Le débit d’entrée G1 est exclu. Il pourrait reproduire une information issue des prélèvements si la source publiait un bilan reconstruit. En réserve, l’écart absolu entre G1 et l’opposé de la somme des prélèvements a une médiane de 0,53656 et un 95e centile de 0,71216. Aucun rang ne ferme le bilan à 0,01 près. Cela écarte une identité arithmétique stricte sur la période et laisse ouverte la provenance des entrées. Le modèle dynamique ne sort de l’enveloppe d’ajustement à aucun rang. Le seuil de pointe fixé sur les données de développement vaut 9,12353 en valeur absolue. La réserve va de 8,66655 à 8,85046. [Protocole](protocole.md) · [Résultats scellés](resultats.json)

Les deux classeurs ont 4 332 lignes et les mêmes sept identifiants. Le code de la publication fournit une arborescence à sept nœuds, utilise les classeurs dans l’ordre des lignes et identifie cinq points actifs. Les classeurs ne contiennent pas de colonne d’horodatage. L’instrumentation, la cadence attestée, les commandes et la synchronisation physique des deux grandeurs restent à documenter. L’essai exploite uniquement les coïncidences de rang à l’intérieur du même classeur de débits et garde ses unités brutes. [Code d’accompagnement épinglé](https://github.com/Lirdon/EnG2S/blob/45c7d2f2fa760bd528c1f74dc6a0d2d7e01b0e80/script/get_data.py)

Le masque est projeté avant l’estimation. Les prédictions sont scellées avant révélation de la cible. Quatre tests vérifient le masque, la causalité, le calcul et la détection d’une modification des fichiers. Le rejeu complet reproduit les sept fichiers à l’octet près. Une seconde lecture XML des valeurs réservées et un calcul en décimales confirment les erreurs, la couverture et l’absence de pointes. Les deux exécutions ont pris moins d’une seconde chacune en séquentiel. [Empreintes du protocole](protocol.sha256) · [Vérification indépendante](recheck.py)

## Reproduire sans publier de mesures

Dans un répertoire temporaire, copier le contenu de ce dossier et placer
les deux fichiers de la [version 2 de Yuan et al.](https://zenodo.org/records/13927178)
sous les noms `preair_G.xlsx` et `preair_P.xlsx`. Les empreintes vérifient
la version avant l’extraction. Sous Python 3.11 avec la bibliothèque standard,
lancer une fois les commandes suivantes, sans dossier `sealed` préexistant.

```sh
sh run.sh sealed
python3 -B recheck.py
cmp resultats.json sealed/results.json
```

Le [programme](predict.py) ajuste une régression **linéaire à pénalité
quadratique** sur les coefficients standardisés, sans carré des prédicteurs.
Cette précision lève l’ambiguïté du terme « régression quadratique » du
protocole conservé avec son empreinte originale. La série d’air comprimé
ne documente aucune erreur en kg/s sur un réseau de gaz naturel.
