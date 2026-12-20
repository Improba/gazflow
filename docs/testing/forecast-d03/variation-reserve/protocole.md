# D03 · Confrontation indépendante des prévisions horaires

La comparaison porte sur la demande synthétique en kg/s. Elle oppose le candidat
de variation à la persistance D03 qui reprend le créneau de la veille à la même
heure civile. L’émission au début du créneau couvre l’heure qui suit. La semaine
de notation commence le 3 février 2025 à minuit en Europe/Paris. Elle compte
168 heures après 70 jours d’historique, sans changement d’heure civile.

Le corpus réservé couvre des hausses et baisses de niveau, avec et sans retour,
des variations progressives, trois perturbations brèves et trois témoins sans
changement de niveau. Les profils de fond couvrent un cycle quotidien exact,
un cycle avec différence entre semaine et week-end et un cycle avec variations
intra- et interjournalières. Le développeur reçoit uniquement le contrat
d’appel. Les paramètres et graines restent dans `reserve.json` jusqu’à
l’ouverture. Après ouverture, cette réserve est consommée.

Chaque cas passe une fois par mode. Le mode R12 rend la mesure disponible à
l’heure de début du créneau plus deux heures. Le mode variable répartit les
réceptions entre deux et sept heures, avec d’éventuelles réceptions hors ordre.
Une réception à l’instant d’émission est incluse. Le programme compare les
prévisions et intervalles émis sur des préfixes recalculés après retrait de
toutes les observations encore indisponibles à la dernière émission. Les
préfixes couvrent la veille de la réserve, de part et d’autre de la réception des
premières mesures lors des transitions, et la fin. Il contrôle aussi les dates
de réception revendiquées par le candidat à chaque émission.

Les pointes sont les débits atteignant le quantile empirique 95 % des débits des
14 jours qui précèdent la réserve et disponibles à la première émission.
Le seuil est fixé par cas et mode avec le rang arrondi par excès. La notation
utilise les mêmes créneaux émis pour les deux méthodes. Elle publie les
effectifs attendus et appariés, l’erreur absolue moyenne, le biais, l’erreur
absolue maximale, l’erreur de volume signée et la somme des erreurs horaires
absolues, ainsi que l’effectif, la couverture observée et la largeur moyenne
des intervalles. Les volumes multiplient la somme des erreurs en kg/s par
3 600 s. Les tableaux portent sur les sept jours, chaque journée, les pointes,
les 24 premières heures du changement et les 24 premières heures du retour,
lorsqu’elles existent dans la réserve. L’intervalle reste descriptif.

Tous les critères s’appliquent séparément aux deux modes. Ils ont été fixés
avant l’essai. Toutes les émissions de la semaine doivent être appariées.
Tous les contrôles de causalité doivent passer.

- Sur les changements abrupts de niveau, avec et sans retour, exiger au moins
  10 % de gain de MAE sur chacun des trois agrégats par créneau, sept jours,
  pointes et premières 24 h du changement.
- Pour chaque cas, tolérer au plus 0,05 kg/s de hausse de MAE sur sept jours
  et 0,10 kg/s aux pointes, lorsqu’il en existe. Tolérer au plus 30 240 kg de
  hausse de la valeur absolue de l’erreur de volume sur sept jours, soit
  0,05 kg/s de hausse équivalente du biais absolu.
- Pour chaque jour témoin, tolérer au plus 0,05 kg/s de hausse de MAE. Pour
  chaque fenêtre de 24 h suivant un retour, tolérer au plus 0,10 kg/s de hausse.

Les marges absolues gardent le critère interprétable lorsque la référence est
exacte. La tolérance de comparaison numérique est de 10⁻¹⁰ dans l’unité du
critère. Le verdict synthétique concerne les familles construites et ces
délais. L’extrapolation aux séries opérationnelles nécessite une évaluation
distincte sur leurs dates réelles de réception.

## Rejeu

Python 3.11 ou ultérieur et les données de fuseaux IANA du système suffisent.
Les deux modules, le corpus, le programme, les réglages et cette note sont
vérifiés par SHA-256 avant et après le calcul. Avant de lancer le seul essai
exploratoire autorisé, vérifier l’empreinte de `gel.sha256` communiquée au
responsable et attendre son accord. Publier le rapport intégral, y compris les
échecs. Un ajustement ultérieur exige une nouvelle réserve.

Depuis le répertoire `work/reserve31`, avec les deux révisions gelées :

```sh
python3 -B evaluate.py \
  --candidate ../demande31/scripts/forecast-d03/variation.py \
  --baseline ../prod30/scripts/forecast-d03/forecast.py \
  --output resultats.json
```
