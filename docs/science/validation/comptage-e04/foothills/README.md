# R19 · Volume, pouvoir calorifique et énergie sur seize jours gaziers

**Un meilleur cumul peut cacher une erreur de date.** Sur les seize jours du
rapport Foothills, la reconstruction [E04](../../../../testing/comptage-e04.md)
dépasse le total publié de 120,47 GJ. Après décalage circulaire des pouvoirs
calorifiques supérieurs (PCS), cet écart tombe à 54,32 GJ. Le contrôle par jour
détecte alors quinze désaccords. Les deux cumuls restent compatibles avec
les arrondis supposés.

## Comparaison

Le [rapport de calcul](comparaison.json) conserve les quatre scénarios.
Le volume publié de 65 404 200 m³ et l’énergie publiée de 2 571 867 GJ
correspondent aux sommes des seize lignes. Le [lecteur](foothills.py)
envoie uniquement les volumes et les PCS à E04. Il réserve l’énergie
affichée à la comparaison, sans en déduire le PCS.

| Scénario | Jours couverts en énergie | Énergie E04 (GJ) | Écart absolu moyen journalier (GJ) | Jours incompatibles avec les arrondis |
|---|---:|---:|---:|---:|
| Même date | 16 | 2 571 987,47 | 9,404 | 0 sur 16 |
| PCS décalés d’un jour, celui du 16 affecté au 1er | 16 | 2 571 921,32 | 435,493 | 15 sur 16 |
| PCS du 15 retiré | 15 | Total indisponible | 8,548 | 0 sur 15 |
| PCS du 14 reporté au 15 | 16 | 2 574 851,66 | 188,416 | 0 sur 15 et un jour sans borne |

L’écart absolu maximal atteint 22,25 GJ aux dates publiées, puis
2 912,944 GJ après décalage. Le 11, les PCS successifs sont identiques
à la précision affichée. Les trois perturbations sont artificielles.
Elles ne décrivent aucune erreur constatée chez l’opérateur.

Sans le PCS du 15, les seize volumes restent disponibles, le sous-total
vaut 2 411 136,22 GJ et le PCS moyen ne pondère que les quinze volumes
appariés. Reporter la veille augmente l’énergie de 2 864,19 GJ par rapport
au calcul aux dates publiées. La substitution porte sa source et son
motif. Faute de borne défendable sur la variation du PCS, les bornes du
total deviennent inconnues. L’arrondi du 14 ne borne pas le défaut
de représentativité du 15.

## Données et hypothèses

* [TC Energy, présentation opérateur TC eConnects, pages 30 et 31](https://www.tccustomerexpress.com/docs/ab_nominations/TC%20eConnects%20Operator%20Presentation.pdf#page=30).
  La page 31 présente un exemple de rapport journalier pour un point de
  la zone 9 de Foothills en Saskatchewan, du 1er au 16 avril 2024.
  La page 30 précise l’unité du pouvoir calorifique sur les jours communs.
  Une ligne représente un jour gazier. Les volumes en milliers de m³ sont
  supposés déjà ramenés à la référence. Le PCS en MJ/m³ est divisé par
  3,6 pour obtenir des kWh/m³. Un kWh vaut 0,0036 GJ.
* Les [conventions Foothills, §1.12, 1.19, 1.21 et 1.43](https://www.tccustomerexpress.com/docs/fh_regulatory_tariff/General-Terms-and-Conditions-Effective-January-1-2015.pdf#page=5)
  motivent les hypothèses de gaz sec, PCS, volume à 15 °C et
  101 325 Pa absolus, combustion à la température standard interprétée
  comme 15 °C. La journée commence à 09 h en heure centrale, interprétée
  avec `America/Chicago`, donc 14 h UTC sur cette fenêtre. Ces hypothèses
  ne sont pas toutes explicitées sur la capture. Un décalage commun des
  trois colonnes resterait invisible.
* On suppose un arrondi au plus proche de chaque affichage. Les
  demi-largeurs valent 50 m³, 0,005 MJ/m³ et 0,5 GJ. Un jour est
  incompatible si les bornes du [produit volume × PCS](../../../model/comptage-energie-e04.md)
  et celles de l’énergie publiée ne se recoupent pas. Les tests refont
  le produit directement en milliers de m³ et MJ/m³, donc en GJ, à
  0,00001 GJ près. Ces plages représentent la résolution d’affichage.
  Elles n’estiment aucune incertitude instrumentale.

Le rapport public est externe au calcul GazFlow. L’énergie peut provenir
des mêmes appareils ou d’un même calcul amont que le volume et le PCS.
La présentation ne certifie ni l’origine terrain des chiffres ni la
méthode d’agrégation journalière. Les entrées reprennent la catégorie
`measured` du rapport avec le drapeau prudent `suspect`. Cette vérification
porte sur la cohérence du décompte publié. La correction pression,
température et compressibilité, le transport de qualité jusqu’au point de
livraison et la facturation restent hors preuve.

## Reproduction

Depuis la racine, avec Python 3.10 ou plus récent, la base de fuseaux et
`pdfimages` de Poppler. Le PDF demeure hors dépôt. Le lecteur vérifie son
empreinte puis lit les chiffres de la page 31 en comparant exactement
les pixels aux dix chiffres présents dans les dates. Il compare le résultat
à l’empreinte d’une transcription visuelle indépendante, une ligne par
jour au format `JJ,PCS,volume,énergie`, point décimal, respectivement deux,
une et zéro décimale, sans en-tête, fin de ligne LF. Tout changement du
PDF ou écart de transcription interrompt le rejeu. Sans `E04_PDF`, les
trois contrôles autonomes restent exécutables.

```sh
set -eu
D=docs/science/validation/comptage-e04/foothills
W=$(mktemp -d)
export E04_PDF="$W/tc.pdf"
curl -fsSL 'https://www.tccustomerexpress.com/docs/ab_nominations/TC%20eConnects%20Operator%20Presentation.pdf' -o "$E04_PDF"
nice -n 18 python3 -B "$D/foothills.py" "$E04_PDF" > "$W/rejeu.json"
cmp "$D/comparaison.json" "$W/rejeu.json"
nice -n 18 python3 -B -m unittest discover -s "$D" -v
```
