# H₂-SimNet V2, préparation et rejeu R12

La [publication de Senese et al.](https://doi.org/10.5281/zenodo.17871393) fournit des simulations MATLAB/Simscape sous [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). L’archive de 509 236 976 octets reste hors du dépôt. [Le protocole](protocol.json) fixe l’empreinte SHA-256 du téléchargement et le MD5 publié sur Zenodo. Les contrôles portent sur le scénario nominal `down` et ses versions bruitée et sans bruit.

## Recevabilité

Le lecteur inspecte le XML des modèles sans exécuter MATLAB ni les scripts. Les modèles nominaux `center` et `up` comptent chacun dix capteurs de pression et trois de débit, contre douze et quatre colonnes dans leurs CSV. Le cas `down` contient douze voies de pression activées en [mode absolu](https://www.mathworks.com/help/simscape/ref/pressuretemperaturesensorg.html), quatre voies de débit massique, sept conduites et trois blocs sources de pression. La concordance des nombres ne garantit pas la localisation physique de chaque canal. Les douze sorties de température sont désactivées. Les CSV nominaux ne contiennent pas l’historique complet des commandes.

Dans le bloc [Gas Properties](https://www.mathworks.com/help/simscape/ref/gaspropertiesg.html) de chacun des trois modèles, la valeur inscrite pour la constante massique est 0,287 kJ/(kg K). Avec les valeurs NIST de la [constante molaire](https://physics.nist.gov/cgi-bin/cuu/Value?r=) et de la [masse molaire du dihydrogène](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1333740&Mask=1), on obtient environ 4,124 kJ/(kg K) pour H₂ pur. Le fichier ne suffit pas pour identifier la composition ni les paramètres effectivement activés à l’exécution. Aucune hypothèse de gaz pur ou de teneur en H₂ n’est tirée du nom du jeu. R12 utilise ces données pour le traitement des séries. Ce banc ne valide ni une EOS CH₄/H₂ ni la physique d’un réseau instrumenté.

## Séparation des séries

La grille impose une ligne par seconde, de 0 à 19 999 s incluses, et toutes les étiquettes nominales nulles. Le lecteur multiplie les pressions en MPa par 10⁶, conserve les débits signés en kg/s et écarte les étiquettes. L’origine Unix est arbitraire et la réception est simultanée à la mesure. L’incertitude de chaque voie est estimée par l’écart-type d’échantillon du bruit sur la seule période de calibration. Elle n’est pas une incertitude métrologique.

| Période, fin exclue | Produit | Contenu |
|---|---|---|
| 0 à 4 000 s | `calibration.json` | 64 000 valeurs bruitées des 16 capteurs |
| 4 000 à 5 000 s | Aucun | Marge entre les deux périodes |
| 5 000 à 20 000 s | `observations.json` | 210 000 valeurs bruitées, PS2 et MFS4 masqués |
| 5 000 à 20 000 s | `withheld.json` | 240 000 valeurs propres réservées à l’évaluateur, hors du calcul |
| Ensemble | `manifest.json` | Empreintes des sources et fichiers transformés, métadonnées des modèles |

## Reproduire

Depuis la racine du dépôt, disposer de l’archive originale et lancer les commandes suivantes. Le lecteur Python n’utilise que la bibliothèque standard. Le conteneur de rejeu reçoit uniquement le fichier d’observations.

```sh
out="$(mktemp -d)"
case_dir=docs/science/validation/series/h2-simnet
python3 -B "$case_dir/test_import.py"
python3 -B "$case_dir/simnet.py" "$HOME/Downloads/H2-SimNet-Dataset.zip" "$out/down"
docker compose run --rm --no-deps -T -v "$out/down/observations.json:/observations.json:ro" back \
  cargo run --locked -p gazflow-study --example replay_simnet -- /observations.json
```

Deux conversions ont produit les trois fichiers de données identiques à l’octet près. Le [rejeu D01](../../../../testing/replay-d01.md) a relu 210 000 valeurs en continu et après reconstruction depuis un point de reprise sérialisé à 12 500 s. La grille, les unités, les lectures et le journal complet concordent. Les [empreintes et le verdict](evidence.json) portent sur le rejeu seul. La [notation indépendante sur deux capteurs masqués](../h2-simnet-d02/results.md) conserve les deux échecs du modèle statistique gelé.
