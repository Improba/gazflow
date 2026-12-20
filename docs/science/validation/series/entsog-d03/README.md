# D03 · Flux journaliers publiés par GTS, essai indépendant

**La médiane calendaire échoue aux deux sorties.** Sur les journées communes, la persistance obtient les plus faibles erreurs absolues moyennes. Aucun modèle n’est évalué sur l’intégralité du test, malgré 366 valeurs confirmées pour chacune des sorties. Cet essai porte sur la prévision D03 et reste distinct de l’estimation de capteurs D02.

## Résultat réservé, année 2024

| Sortie GTS | Jours communs sur 366 | MAE persistance | MAE semaine précédente | MAE médiane | Couverture médiane | Demi-largeur médiane |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Hilvarenbeek | 259 (70,8 %) | 17,30 GWh/j | 18,59 GWh/j | 22,60 GWh/j | 96,1 % | 77,16 GWh/j |
| Zevenaar | 233 (63,7 %) | 20,70 GWh/j | 23,58 GWh/j | 30,40 GWh/j | 93,6 % | 103,23 GWh/j |

Le [protocole](protocole.md) exigeait au moins 330 jours communs, une MAE inférieure aux deux références et une couverture d’au moins 90 % par sortie. La médiane respecte seulement la couverture globale. À Zevenaar, elle couvre une des douze pointes appariées, avec un biais de −119,52 GWh/j sur ces journées. Aucune pointe appariée ne franchit le seuil de calibration à Hilvarenbeek. Le [résultat complet](resultats.json) expose les erreurs signées, les week-ends et le nombre de jours disponibles pour chaque méthode. Les journées de 23 h et de 25 h ont été conservées aux deux points.

Le délai observé entre la fin du créneau et la disponibilité retenue atteint une médiane de 75,9 h à Hilvarenbeek et 98,2 h à Zevenaar. Le champ `lastUpdateDateTime` décrit la publication du contenu de la ligne. Les versions antérieures et les heures de première publication restent inconnues. Quelques révisions sont datées bien après la fin des créneaux. Le lecteur rend celles-ci indisponibles jusqu’à leur horodatage. L’équivalence avec la disponibilité opérationnelle d’origine reste ouverte. Les résultats concernent de l’énergie transportée publiée et les jours communs, avec des cibles et entrées d’une même série à des dates distinctes. Ils n’établissent ni une précision sur l’ensemble de la période, ni une relation avec les capteurs et commandes H₂-SimNet. [Champs d’export ENTSOG, §7.4.6.1](https://transparency.entsog.eu/pdf/TRA158_TP%20Data%20Publication%20Format_%20FINAL.pdf#page=121) · [Documentation scientifique JRC](https://publications.jrc.ec.europa.eu/repository/bitstream/JRC134242/JRC134242_01.pdf#page=32)

## Provenance et rejeu

Producteur Gasunie Transport Services, [ENTSOG TP 20-12-2026](https://transparency.entsog.eu/) · [Conditions d’utilisation, art. 5](https://transparency.entsog.eu/pdf/TRA0394_20161115_ENTSOG_TP_Privacy_TC_of_Use_Rev_3.pdf#page=4). Les deux exports JSON publics sont conservés localement. Les conditions de la plateforme autorisent le téléchargement et l’usage avec attribution. La présente preuve contient les calculs dérivés. Les réponses téléchargées ultérieurement peuvent évoluer.

Le [scellé](scelle.json) contient les seuils calculés sur 350 jours de calibration communs, les empreintes des données de calibration, du protocole et du lecteur. Les [empreintes avant ouverture](avant-ouverture.sha256) sont horodatées dans [le fichier UTC local](avant-ouverture.utc). Le téléchargement test a suivi ce contrôle. Deux requêtes étroites ont suffi au calcul. [Export de calibration, décembre 2022 et 2023](https://transparency.entsog.eu/api/v1/operationaldatas.json?pointDirection=NL-TSO-0001ITP-00038exit%2CNL-TSO-0001ITP-00259exit&indicator=Physical%20Flow&from=2022-12-01&to=2023-12-31&periodType=day&timezone=UTC&limit=1500) · [Export réservé, année 2024](https://transparency.entsog.eu/api/v1/operationaldatas.json?pointDirection=NL-TSO-0001ITP-00038exit%2CNL-TSO-0001ITP-00259exit&indicator=Physical%20Flow&from=2024-01-01&to=2024-12-31&periodType=day&timezone=UTC&limit=1500)

Avec Python 3.10+ et la base locale des fuseaux IANA, depuis ce dossier, garder les noms `calibration.raw.json` et `test.raw.json` pour les exports. Le code `1` est attendu à la notation. Le code `2` indique un refus du lecteur, par exemple un scellé incompatible.

```sh
sha256sum -c avant-ouverture.sha256
python3 -B -m unittest -v
python3 -B forecast.py calibrer calibration.raw.json > scelle-rejoue.json
cmp scelle.json scelle-rejoue.json
python3 -B forecast.py noter calibration.raw.json scelle.json test.raw.json > resultats-rejoues.json
cmp resultats.json resultats-rejoues.json
```
