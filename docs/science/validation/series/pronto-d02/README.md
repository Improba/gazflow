# R12 et D02 · Estimation sur l’alimentation d’air du banc PRONTO

**PRONTO fournit des cibles expérimentales indépendantes et variables de pression et de débit d’air. Le transfert à l’essai réservé échoue sur les trois capteurs masqués.** Les 3 481 dates notées sont toutes en dehors du domaine observé pendant l’ajustement. Cet échec documente la portée de l’estimateur causal sur deux journées du banc. Le circuit aval air-eau conserve sa nature multiphasique. [Dépôt primaire PRONTO](https://doi.org/10.5281/zenodo.1341583) · [Publication et schéma du banc](https://doi.org/10.1016/j.jprocont.2019.04.009)

## Mesures et cibles

`PT312` mesure la pression de livraison d’air. `FT302` et `FT305` mesurent séparément le débit des deux branches d’alimentation. Ces trois voies sont masquées ensemble. Les observations comprennent les pressions de la zone de mélange, du sommet de la colonne et du séparateur, ainsi que l’air extrait du séparateur et les deux apports d’eau. Les débits amont sont publiés en Sm³/h et l’air extrait du séparateur en m³/h. Les valeurs sont conservées dans leurs unités. Les commandes et les éventuelles copies de capteurs restent masquées. Les seules sorties aval n’identifient pas en général la répartition des débits entre les branches d’air. Les filtres à 5 s et 30 s ajoutent une mémoire causale empirique à la référence instantanée. Ils ne constituent pas une estimation physique du stock gazeux ou du régime multiphasique. [Protocole scellé](protocole.md) · [Rapport technique, figure 1 et tableau 2](https://zenodo.org/records/1341583/files/Multiphase%20flow%20facility%20case%20study%20technical%20report.pdf?download=1)

## Verdict réservé

La journée de développement du 12 septembre 2017 contient 14 401 lignes à 1 Hz. Les dossiers Test9 et Test10 partagent le CSV process `0912Testday4.csv`, conformément au tableau 12. Le catalogue ZIP affiche les mêmes taille et CRC pour ses deux copies. Le fichier différent de Test11, du 26 juin 2018, contient 3 601 lignes à 1 Hz. Les auteurs décrivent Test11 comme un suivi en conditions saines. L’amorçage de 120 s laisse 3 481 estimations, dont 3 480 ont une persistance comparable. Les 3 481 sont toutes comptées dans les couvertures de la variante dynamique. [Rapport technique PRONTO, p. 11 et 16, tableau 12](https://zenodo.org/records/1341583/files/Multiphase%20flow%20facility%20case%20study%20technical%20report.pdf?download=1) · [Verdict machine](resultats.json)

| Cible | Plage mesurée au test | MAE instantanée | MAE persistance | MAE dynamique | Demi-largeur dynamique | Couverture dynamique |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `PT312`, bar(g) | 0,184 à 1,821 | 0,317 | 1,01148 | 1,01156 | 0,0691 | 0/3 481 (0 %) |
| `FT302`, Sm³/h | ≈ 0 à 125,93 | 84,03 | 644,88 | 644,79 | 162,74 | 160/3 481 (4,60 %) |
| `FT305`, Sm³/h | 1,86 à 208,53 | 192,23 | 702,73 | 702,60 | 110,97 | 40/3 481 (1,15 %) |

Le modèle dynamique échoue à battre la référence instantanée et à couvrir 90 % des valeurs pour les trois cibles. `PT408`, une pression visible au sommet de la colonne aval, suffit à signaler une sortie de domaine à chaque date. Elle varie de 0,0365 à 0,0406 bar(g) au test, tandis que son domaine d’ajustement allait de 0,887 à 3,184 bar(g). `PT417` et `PT403` sortent aussi du domaine sur 380 et 418 dates respectivement. Ces écarts signalent une rupture de support entre les campagnes. Les pièces consultées ne permettent pas de l’attribuer avec certitude à un effet hydraulique, à un changement de configuration ou à un changement instrumental. Les erreurs très grandes de débit, dont des estimations non physiques, sont conservées. Aucune validité ne peut être extrapolée à un régime commun, puisque ce test ne fournit aucune date commune à ce domaine. Les différences de conditions entre les campagnes se contrôlent par voie, sans introduire de capteur masqué dans l’analyse d’extrapolation.

## Provenance et intégrité

Données d’Anna Stief, Ruomu Tan, Yi Cao et James R. Ottewill, déposées le 16 mai 2019 sous CC BY 4.0, DOI `10.5281/zenodo.1341583`. Les trois requêtes utiles au rejeu extraient environ 1,88 Mo du ZIP de 1,72 Go, sans télécharger les autres expériences. Les deux CSV sont extraits avec contrôle de taille et CRC de l’index. Le MD5 du ZIP complet `13b7464b88bd0a011c20cb26712e48e5` est celui de la notice. Le PDF technique indépendant a été vérifié avec son MD5 publié `0ac786139a3ed25c4744324d5a3fc499`. [Archive primaire](https://zenodo.org/records/1341583/files/PRONTO%20benchmark%20case%20study.zip?download=1) · [Métadonnées, tailles et empreintes](https://zenodo.org/api/records/1341583) · [Licence](https://creativecommons.org/licenses/by/4.0/)

Le protocole et le modèle numérique ont été scellés à 10:39:14 UTC, avant récupération du membre réservé à 10:39:24 UTC le 20 décembre 2026. La lecture réservée a d’abord refusé une signature UTF-8 d’en-tête, puis la représentation Excel de sa colonne de temps. La correction traite ces deux représentations et vérifie chaque horodatage Excel à 0,5 s de la grille déclarée. Elle n’a suscité aucun changement des coefficients, demi-largeurs, mesures de développement ou critères. La comparaison numérique au gel initial est reproductible. Les prédictions issues du dossier sans cibles ont été scellées à 10:40:23 UTC avant notation. Le rejeu reproduit six fichiers à l’octet près, du modèle au verdict. Cinq tests passent et une empreinte erronée des prédictions est refusée avant la lecture des cibles. [Gel initial](gel-initial/avant-ouverture.sha256) · [Empreintes du lecteur corrigé](apres-correction-bom.sha256) · [Empreinte des prédictions](avant-notation.sha256)

## Autres sources examinées

- **PSIG-1010, Osiadacz et Chaczykowski.** Mesures de réseau réel présentées graphiquement. La pression et la température d’entrée et le débit à la livraison sont des conditions imposées du calcul de l’article. Les comparaisons instrumentées de sortie portent sur la pression et la température. Aucun fichier de mesures numériques indépendant pour les deux cibles n’a été identifié. [Article institutionnel, § Case study et figures 3 à 7](https://repo.pw.edu.pl/docstore/download/WUT22187205beb14d3383ce8bdcf2ddbb72/Verification_of_transient_gas_flow_simulation_model.pdf)
- **MYNTS, PIGNN Gas Surrogate.** L’archive de démonstration documente 400 scénarios d’ajustement et 100 de validation sur GasLib-582, avec pressions nodales et débits de conduites. Les scénarios sont stationnaires et le dépôt ne livre pas le générateur MYNTS. Un témoin de chroniques dynamiques manque. [Données et périmètre du dépôt](https://github.com/cceekkigg/PIGNN-Gas-Surrogate#data)
La [vérification ultérieure de Yamal](../../transient/yamal/README.md)
a rétabli les paramètres du commit qui publie les instantanés. Ceux de
la révision recensée ci-dessous ont changé.

- **GasTranSim.jl, Yamal.** L’inventaire public contient 60 instantanés JSON de `yamal-europe-snapshot-0.json` à `yamal-europe-snapshot-59.json` au commit `4a21da84e7cb94e3e6ef2b12cbe1d05810d49525`. Ils constituent une piste numérique indépendante à vérifier séparément sur les unités, les champs imposés et les sorties internes. [Dossier des instantanés](https://github.com/kaarthiksundar/GasTranSim.jl/tree/4a21da84e7cb94e3e6ef2b12cbe1d05810d49525/examples/output/solution)

## Reproduction du verdict existant

Utiliser Python 3.10+ avec sa bibliothèque standard, un seul fil et un dossier neuf. Copier `observer.py`, `pronto_zip.py`, `test_observer.py`, `protocole.md`, `fetch.sh` et, si disponibles, les plages archivées `pronto-catalogue.tail`, `developpement.zip-part`, `reserve.zip-part`. Le code 1 de la dernière commande est attendu. Le code 2 indique un refus.

```sh
python3 -B -m unittest -v
# À exécuter seulement si les plages correspondantes manquent.
bash fetch.sh index
bash fetch.sh developpement
nice -n 18 python3 -B pronto_zip.py developpement
nice -n 18 python3 -B observer.py ajuster
modele=$(sha256sum modele.json | cut -d ' ' -f 1)
# À exécuter seulement si la plage réservée manque.
bash fetch.sh reserve
nice -n 18 python3 -B pronto_zip.py reserve
nice -n 18 python3 -B observer.py preparer --modele-sha256 "$modele"
mkdir prediction
cp modele.json manifeste.json observations.json prediction/
(cd prediction && nice -n 18 python3 -B ../observer.py predire --modele-sha256 "$modele")
cp prediction/predictions.json predictions.json
predictions=$(sha256sum predictions.json | cut -d ' ' -f 1)
nice -n 18 python3 -B observer.py noter --modele-sha256 "$modele" --predictions-sha256 "$predictions"
```
