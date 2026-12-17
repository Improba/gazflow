# D10 · Recette consolidée hors ligne

La recette relit les preuves R12 à R15 depuis leurs fichiers d’origine, vérifie leurs empreintes et reconstitue la couverture et les périodes sans résultat exploitable. Les [preuves attendues](../../scripts/d10/protocole.json) distinguent les pièces du dépôt et le dossier historique externe. Les fichiers d’entrée sont ouverts en lecture. La consolidation n’exécute aucun solveur et n’utilise aucun service réseau.

## Données mesurées

Les mesures publiques utilisables ici sont les chroniques de demande agrégée ODRÉ de D03. Dates de réception rétrospectives, exclusions civiles, couverture des prévisions, erreurs et périodes sans observation restent liées à leur série et à leur scénario de disponibilité. En 2025, le scénario principal compare les quatre méthodes sur 8 616 des 8 760 émissions par série de distribution, et sur 7 728 émissions des centrales. La méthode retenue selon 2024 reste sous 90 % de couverture empirique sur chacune des cinq séries du scénario principal. Le scénario de sensibilité à 24 h contient des prévisions par méthode et zéro créneau commun aux quatre méthodes. Il ne permet aucun choix de méthode sur ce sous-ensemble. Les plages UTC sans prévision dans ce scénario sont datées à partir de la méthode retenue sous le scénario principal, identifiée dans `methode_des_absences`. Les mesures hydrauliques locales synchronisées restent absentes. [Prévision D03](forecast-d03/README.md)

## Simulations et témoins

| Preuve | Résultat et couverture conservés |
| --- | --- |
| D01 | H₂-SimNet `down` est une simulation publique. Le rejeu reprend à la même seconde et retrouve 210 000 valeurs, sur 14 voies. PS2 et MFS4 restent masqués. Le témoin synthétique horaire donne 148 entrées identiques sur les deux archives de rejeu, dont une correction et un doublon. |
| D02 statistique | Les 15 000 points réservés de chaque canal restent rapportés. PS2 donne une erreur absolue moyenne de 107 649,84 Pa contre 39 736,07 Pa pour la persistance et une couverture de 0 %. MFS4 donne 0,55868 kg/s contre 0,82408 kg/s et une couverture de 82,01 %. PS2 échoue sur les deux critères et MFS4 sur la couverture. Les 2 979 extrapolations restent visibles. |
| D02 hydraulique | Sur 4 200 créneaux d’une conduite analytique, le rapport donne les UTC sans estimation pour chaque méthode. La fenêtre publie 4 194 états. Sur les 4 191 points communs, son erreur absolue moyenne vaut 35,532 Pa contre 110,427 Pa pour la persistance. L’intervalle empirique de ce témoin couvre tous les états publiés. |
| D04 | 15 cycles, 40 fenêtres complètes en continu et 32 après reprise. Le rapport date les deux rattrapages périmés et les cinq émissions dont l’état était indisponible ou trop ancien. L’écart maximal de pression vaut 67,412 Pa. L’essai de budget dépassé reste explicite. |
| D05 | Les dix trajectoires réservées totalisent 627 créneaux. Cinq pertes sur sept sont détectées, avec trois localisations uniques et deux ambiguës. Deux pertes sont manquées, dont une intégralement masquée. Les trois dérives et cinq indisponibilités sont détectées et les périodes non observables restent détaillées. |
| D07 historique | 105 arrivées, 100 identifiants, cinq doublons et une correction. La coupure simulée survient après le paquet 40. Les trois adaptateurs produisent les mêmes archives et le témoin reconnaît comme périmée la mesure âgée de 61 s. Les autorisations réelles relèvent de la recette courante protégée. |

Les [résultats D02 hydrauliques](estimation-d02-results.md), [statistiques H₂-SimNet](../science/validation/series/h2-simnet-d02/results.md), [D04](anticipation-d04.md) et [D05](incidents-d05.md) décrivent leurs protocoles respectifs. Ces essais s’appliquent à leurs bancs isolés. Les sollicitations ODRÉ d’une conduite fictive restent des simulations hydrauliques.

## Reproduire et ajouter les vérifications courantes

Depuis la racine du dépôt, utiliser Python 3.11 ou supérieur. `preuves_historiques` désigne la racine `implementation` de la session précédente. Les chemins relatifs et empreintes sont fixés dans le protocole.

```bash
python3 -B -m unittest discover -s scripts/d10 -v
python3 -B scripts/d10/recette.py --archives "$preuves_historiques" > d10-historique.json
```

Pour joindre les résultats courants, utiliser la sortie complète de la [recette protégée D07](connecteurs-d07.md), la sortie du [test navigateur D08](transport-plan-d08.md) et le JSON du [banc de continuité D09](continuite-d09.md). La consolidation vérifie les 16 noms de test D07, les refus de fin de recette et la confirmation de l’attestation v3. Elle contrôle les empreintes des plans D08 et les deux motifs de rejet. Elle vérifie ensuite les critères D09 scellés, la couverture à la réouverture, le créneau absent et la vérification d’une attestation restaurée dans le rapport D09 v2. Les preuves antérieures sans attestation restent consultables avec un statut incomplet pour cette vérification. Un échec enregistré reste visible avec son motif et son étape.

```bash
python3 -B scripts/d10/recette.py --archives "$preuves_historiques" \
  --d07-log "$d07_log" --d08-log "$d08_log" --d09-report "$d09_report" \
  --require-current > d10-consolide.json
```

Sans trace, un contrôle garde le statut `absent`. Une trace fournie sans preuve suffisante prend le statut `incomplet`. Avec `--require-current`, le code 1 signale une vérification encore ouverte, sans supprimer le rapport. Le code 2 signale un problème de lecture ou d’intégrité d’une preuve historique. Un décompte distinct conserve les échecs scientifiques connus, même après réception de toutes les preuves courantes. Les contre-essais couvrent une empreinte modifiée, l’absence d’une cible réservée, une trajectoire tronquée et l’omission des contrôles D07, D08 et D09. La consolidation documente des recettes distinctes de F3. Une validation de terrain et les démonstrations de performance et de manœuvres B14 demandent leurs propres preuves.

Le contrôle D09 v2 compare également l’empreinte et la date du créneau resoumis avec celles de l’entrée perdue, vérifie le refus de la révision périmée et confronte les trois états successifs du réseau, de la correspondance et de la fraîcheur des mesures. Une attestation de restauration ne suffit pas en cas de contradiction. D07 et D08 restent des recettes distinctes. En l’absence d’empreinte commune du binaire dans leurs journaux, cette consolidation seule ne suffit pas à identifier une révision de livraison unique.
