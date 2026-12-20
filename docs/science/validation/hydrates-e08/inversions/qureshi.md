# Hydrates de méthane, confrontation avec trois essais en eau ultrapure

La première plage de désaccord est confirmée par des mesures provenant
d’un autre laboratoire. La seconde reste indécidable. Les deux exclusions
du [modèle E08](../../../model/hydrates-e08.md) restent en vigueur.

## Origine et méthode

[Qureshi, Khraisheh et AlMomani, Scientific Reports 10, 19463 (2020), tableau 3](https://www.nature.com/articles/s41598-020-76443-1#Tab3),
[données sous CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
Les treize couples de température et de pression sont transcrits par essai
dans le [lecteur](qureshi.py). Conversion des MPa en kPa. Il s’agit du
témoin en eau ultrapure et méthane annoncé à 99,9 %, sans inhibiteur.
Le tableau 4 reprend une partie des mesures avec des arrondis différents.
Il ne compte pas comme un essai supplémentaire. Les trois essais du même
laboratoire ne constituent pas trois méthodes de mesure indépendantes.

La pression est supposée absolue, sans correction barométrique.
La [méthode et la figure 4](https://www.nature.com/articles/s41598-020-76443-1.pdf#page=6)
indiquent une précision de 0,1 % pour les capteurs de pression et environ
0,05 K d’incertitude sur l’équilibre. La base du pourcentage n’étant pas
spécifiée, le calcul examine 0,1 % de la lecture, 0,1 % de la capacité de
20 MPa de l’appareil, puis une sensibilité élargie à 1 % de la lecture.
Le calcul ajoute une demi-unité du dernier chiffre affiché, 5 kPa et
0,005 K. Ces hypothèses ne définissent pas des intervalles de confiance.

## Résultats

Le [rapport](qureshi.json) conserve les treize lignes dans chaque calcul.
Six sont hors de la plage de pression de la branche SRD 156 retenue.
Quatre des sept autres touchent les bandes déjà exclues. Pour ces sept
mesures la température interpolée de Nixdorf et Oellrich est inférieure
à l’observation de 0,135 à 0,469 K. Le signe commun mérite une vérification
métrologique. Il ne justifie pas une correction de biais.

| Plage examinée | Observation dans les trois hypothèses |
|---|---|
| 3,992 à 4,354 MPa | Les essais 2 et 3 à 4,23 et 4,24 MPa présentent une température strictement supérieure à celle de la ligne 7 de la série 569 à une pression inférieure. Après prise en compte des demi-largeurs, les écarts minimaux sont de 0,095 et 0,135 K. |
| 5,994 à 6,434 MPa | Les deux observations à 6,10 et 6,13 MPa ne produisent aucune inversion avec les trois séries examinées. Elles ne départagent pas les points antérieurs en conflit. |

Les [inversions précédentes](README.md) et les contrôles d’humidité
restent applicables. L’absence d’inversion est une condition nécessaire
à la monotonie, insuffisante pour certifier la courbe. L’expérience ne
mesure ni la rosée du gaz sec ni la cinétique sur une conduite.

## Reproduction

Depuis la racine, après [acquisition du corpus](../README.md), exécuter
les commandes suivantes. Le lecteur ne charge aucun fichier distant.

```sh
export E08_SOURCE="$PWD" E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
D=docs/science/validation/hydrates-e08/inversions
python3 -B "$D/qureshi.py" "$E08_CACHE" | cmp - "$D/qureshi.json"
python3 -B -m unittest discover -s "$D"
```
