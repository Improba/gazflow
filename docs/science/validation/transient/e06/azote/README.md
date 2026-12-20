# R21 · Audit du classeur d’azote de l’essai 11

**Le classeur permet de relire quantitativement les pressions et températures instrumentées. Trois cadences de pression se succèdent dans les données livrées. R21 reste ouvert.** [Critères E06](../README.md)

Données de S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang et S. W. Løvseth, SINTEF Energy Research, dépôt v1 du 31 août 2020, DOI `10.5281/zenodo.3928227`. Le classeur `Exp11_N2_51.3bar_10.0C.xlsx` est sous licence CC BY 4.0, indiquée dans `Overview`. Le [résultat dérivé](observations.json) conserve les deux empreintes et les références d’origine. [Notice Zenodo](https://zenodo.org/records/3928227) · [Classeur de l’essai 11](https://zenodo.org/records/3928227/files/Exp11_N2_51.3bar_10.0C.xlsx?download=1) · [Licence CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)

## Inventaire et horloges

Le classeur indique 51,3 bar et 10 °C à l’état initial, un diamètre intérieur de 40,8 mm et une longueur à 10 °C de 61,654 m. Les 52 voies totalisent 1 468 263 mesures. Chaque mesure a une date sur son axe. Les 15 colonnes temporelles sont strictement croissantes, avec zéro ligne intérieure vide et zéro valeur capteur manquante sur les lignes horodatées. Les cellules vides en fin de série reflètent les longueurs de colonnes distinctes. Les positions nominales et à 10 °C restent associées à chaque capteur intérieur.

| Voies | Échantillons par voie | Pas archivés hors transitions |
| --- | ---: | --- |
| 16 pressions intérieures `tPT`, en bar | 58 197 | 8 à 11 µs jusqu’à 0,348165 s, puis 0,990 à 1,001 ms, puis 33,338 à 33,341 ms |
| 23 températures fluides `tTT`, en °C | 18 287 | 0,998 à 1,001 ms jusqu’à 7,697103 s, puis 33,998 à 34,001 ms |
| 11 températures de paroi, en °C | 8 763 | 11,110 à 11,112 ms, puis 44,443 à 44,451 ms |
| Pression extérieure `PT200B`, en bar | 1 830 | Environ 200 ms, avec un intervalle de 400,090 ms entre 7,769778 et 8,169868 s |
| Température extérieure `TT200`, en °C | 18 287 | Axe identique à `tTT` |

`tPT` et `tTT` couvrent environ −0,05 à 366 s et coïncident à 400 dates exactement. Leur première date non négative vaut respectivement +1 et +161 µs. L’origine physique du zéro reste à préciser dans les métadonnées de traitement. Les positions de lignes Excel ne synchronisent pas les mesures. Les transitions de cadence, dont 0,505 et 17,168 ms sur `tPT` et 18,501 ms sur `tTT`, sont conservées dans le JSON. L’intervalle isolé de `PT200B` est compatible avec un échantillon sauté selon la cadence dominante, dont la cause reste indéterminée. La cadence publiée dans l’article décrit l’acquisition et le filtrage. La cadence du classeur est celle à utiliser pour lire les données livrées. [Article des expérimentateurs, §2.2 et §2.4](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf)

## Extrema, métrologie et recevabilité

Les pressions intérieures vont de 0,805326 bar (`PT201`, 1,779666 s) à 51,453733 bar (`PT216`, 0,169889 s). Les températures du fluide vont de −77,580596 °C (`TT273`, 2,549143 s) à 10,828296 °C (`TT214`, 365,868416 s). Les minima et maxima par voie sont datés dans le JSON. Le libellé des pressions dans le classeur est `bar`. Une comparaison en pression absolue exige de documenter explicitement la référence instrumentale.

L’article estime l’incertitude de pression à 60 kPa. Il distingue la cadence de la métrologie et documente la réponse des thermocouples sur un autre essai. La précision des chiffres exportés et les intervalles en microsecondes caractérisent le fichier. Les incertitudes sur les dates de passage et les températures de l’essai 11 restent à établir avant comparaison. L’inventaire contient des pressions et des températures, avec des voies fluides, pariétales et externes distinctes. Il reste à démontrer la compatibilité des frontières, du régime de vitesse et des bilans de masse et d’énergie avec E06. La voie externe `PT200B` a une cadence trop faible pour documenter directement le début du transitoire au pas des pressions internes. [Article, §2.4, §4.1 et §4.3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf)

## Rejeu et refus

Depuis la racine du dépôt, définir `AZOTE_XLSX` avec le chemin du classeur original. Le lecteur Python 3.10+ traite le XML en lecture seule et vérifie le SHA-256 et la somme MD5 publiée. Il conserve les dates en microsecondes entières si leur conversion vers les secondes respecte un pas de représentation binaire. Les familles de pas sont descriptives. Les tests exercent les refus d’empreinte, d’unité, de formule, de nombre non fini, de mesure orpheline et de date incohérente. Le lecteur renvoie le code 2 et un motif en cas de refus.

```sh
A=docs/science/validation/transient/e06/azote
nice -n 18 python3 -B "$A/audit.py" "$AZOTE_XLSX" > observations-rejouees.json
cmp "$A/observations.json" observations-rejouees.json
nice -n 18 python3 -B -m unittest discover -s "$A" -p 'test_audit.py'
```
