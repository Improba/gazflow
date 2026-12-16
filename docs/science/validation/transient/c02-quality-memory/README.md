# C02 · Banc indépendant de transport à mémoire bornée

Le banc suit deux constituants et l'enthalpie spécifique en coordonnée de masse. Les conditions sont construites et les flux sont connus. Les trois méthodes sont le suivi sans réduction, la fusion des lots adjacents à classes fixes de fractions molaires, et le remappage conservatif à cellules de masse égale. Le remappage intègre exactement les recouvrements et transporte la moyenne dans chaque cellule. [Dukowicz et Baumgardner, remappage conservatif](https://data.coaps.fsu.edu/eric_pub/OCP5930/Papers/Remapping.pdf) · [Comparaison eulérienne et lagrangienne pour le gaz](https://www.sciencedirect.com/science/article/pii/S187551001830129X)

## Références fixées avant l'essai

| Cas | Référence et seuil retenu |
|---|---|
| Front de 80 % molaire d'H₂ | Dans 96 kg de CH₄, à 1 kg/s, le premier débit d'H₂ est observé sur le 97e intervalle d'une seconde. Tolérance de passage à 50 % : une seconde. Entre les premiers intervalles à 10 % et à 90 % de l'amplitude, au plus une seconde. |
| Inversion | Après l'entrée de 25 kg du nouveau mélange, le débit est inversé à 1 kg/s, avec du CH₄ à l'autre extrémité. Les 25 premiers kilogrammes soutirés contiennent l'intégralité de l'H₂ apporté. Tolérance de masse d'H₂ : 0,02 kg avant et après le retour du front. |
| Mélange et enthalpie | 8 mol/s de CH₄ et 2 mol/s d'H₂ donnent 20 % molaire d'H₂. Les enthalpies spécifiques de 200 et 500 kJ/kg à la jonction se mélangent par leurs débits massiques. Les plateaux respectent 0,001 en fraction molaire et 50 J/kg. |
| Front près d'une limite | Les recettes à 20,49 % et 20,51 % molaires d'H₂ entourent un seuil de 20,50 %. La réunion des deux lots doit être refusée même si elle tiendrait dans une classe de largeur 0,01. |
| Horizons doublés | Une entrée de 1 kg/s vers une conduite sans soutirage alterne deux recettes d'une même classe au-dessus du seuil protégé. Relever le nombre de lots et la taille JSON du seul état matériel après 128, 256 et 512 s. Le plafond de 24 lots est identique pour les deux méthodes à mémoire bornée. |

Le résidu de flux et d'inventaire cumulé est borné à 10⁻¹⁰ fois l'échelle de masse, de masse de constituant ou d'énergie mesurée. La taille JSON mesure le volume de l'état sérialisé. Elle ne mesure pas la mémoire résidente du moteur.

```sh
python3 docs/science/validation/transient/c02-quality-memory/compare.py
```

## Résultats de la comparaison

| Méthode | Instants à 10 %, 50 %, 90 % (s) | Masse H₂ manquante au retour attendu / relâchée ensuite (kg) | Lots à 128, 256, 512 s |
|---|---:|---:|---:|
| Lots sans réduction | 97 / 97 / 97 | 0 / 0 | 129 / 257 / 513 |
| Lots réduits par classes | 97 / 97 / 97 | 0 / 0 | 2 / 2 / 2 |
| Remappage à masse fixe | 69 / 84 / 107 | 1,6207 / 1,2970 | 24 / 24 / 24 |

Les trois méthodes ferment le bilan et retrouvent le mélange et son enthalpie de palier. Le remappage étale le front sur 38 s et décale le passage à mi-amplitude de 13 s. Il est écarté par les seuils de forme et de passage du banc. En mémoire sérialisée, les lots exacts passent de 7 727 à 15 407 puis 30 767 octets. La fusion reste entre 113 et 115 octets et le remappage entre 2 092 et 2 121 octets. Ces tailles mesurent le modèle du banc, dont la représentation est volontairement indépendante de GazFlow.

## Politique retenue dans le moteur

L'option transitoire `parcel_reduction` est facultative. Sans elle, les anciens calculs conservent leurs règles et leur empreinte d'entrée. Avec elle, le transport essaie de fusionner le lot d'entrée avec son voisin lorsqu'ils sont dans la même classe fixe pour chaque fraction molaire et du même côté de chaque seuil protégé. La fusion conserve la masse et les moles de chaque constituant. En thermique, elle conserve aussi `m(h + gz)`, récupère la température par inversion de l'EOS et conserve le filtre de température du moteur. Les deux sens d'écoulement emploient la même règle.

Les classes ont leurs bornes ancrées à zéro. Une moyenne pondérée par les moles reste dans l'intersection des classes et des demi-intervalles autour des seuils. Ce point est revérifié après calcul pour exclure le franchissement d'une borne par arrondi. Le transport des gaz par grandeurs globales maintient les moles de leurs pseudo-constituants. Un seuil d'espèce, dont la composition n'est pas identifiable dans ce mode, est refusé.

Le plafond porte sur chaque file de matière active. Sans fusion admissible, l'intégration signale la conduite et la capacité atteinte. Elle ne modifie pas l'état avant cet essai. La politique de réduction est sauvegardée avec les lots et reste active à la reprise. Un historique antérieur se lit sans nouvelle politique. Une activation explicite sur un historique déjà trop volumineux est refusée sans le tronquer.

```json
{
  "parcel_reduction": {
    "max_parcels_per_pipe": 24,
    "mole_fraction_bin_width": 0.01,
    "protected_mole_fractions": {"hydrogen": [0.205]}
  }
}
```

Le contrôle d'une limite précise suppose de la déclarer. Les variations internes à une même classe peuvent être lissées. Le plafond de lots ne borne pas le nombre de pas conservés dans le résultat ni les allocations hydrauliques. Les tailles ci-dessous sont celles de l'historique matériel sérialisé par GazFlow, champs du réseau d'essai et politique compris.

| Horizon (s) | Lots historiques | Octets historiques | Lots réduits | Octets réduits |
|---:|---:|---:|---:|---:|
| 128 | 129 | 16 004 | 2 | 663 |
| 256 | 257 | 31 620 | 2 | 663 |
| 512 | 513 | 62 852 | 2 | 663 |

L'essai de référence de la journée GasLib-4197 reste indépendant. Ces chiffres ne préjugent ni du plafond suffisant ni du coût par pas à cette échelle.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_transport --test transient_thermal_transport
docker compose run --rm --no-deps back cargo test --locked -p gazflow-server \
  --test api_v2 api_exposes_calculated_temperature_quality_and_heating_power
```
