# D03-26, contrôle de l’arrondi du lecteur

Le lecteur initial a interrompu la vérification avec le code 2 au champ `scale_mwh` de la série `distribution-idf`, scénario `main`, le 3 mai 2026 à 16 h UTC, soit 18 h à Paris. C’est une erreur de contrôle. Le refus statistique éventuel porte le code 1 et suppose une vérification complète.

## Diagnostic sur la première divergence

En relisant uniquement les points et cibles déjà reçues de cette série dans les prédictions enregistrées, on retrouve ces trois quartiles. Le diagnostic local utilise les entrées de la prévision écrites par le calcul. Il sert à isoler l’opération divergente. La relecture indépendante de toutes les heures repart des fichiers sources.

| Fenêtre | Nombre de résidus | Troisième quartile en MWh |
| --- | ---: | ---: |
| 60 jours | 1 416 | 986,8073502500001 |
| 7 jours | 167 | 1 558,357636 |
| Bloc local de 18 h à minuit | 354 | 867,6823692500011 |

Pour les valeurs binaires de ces trois quartiles, la combinaison exacte aux poids 1/4, 1/2, 1/4 donne la fraction `10931795384424685 / 8796093022208`. Elle tombe exactement à mi-chemin entre deux flottants voisins.

| Opération | Valeur en MWh | Écriture hexadécimale |
| --- | ---: | --- |
| Deux additions successives du lecteur initial, puis division par 4 | 1 242,8012478750004 | `0x1.36b347a52ac77p+10` |
| Fraction exacte convertie une fois en flottant | 1 242,8012478750002 | `0x1.36b347a52ac76p+10` |
| Fichier scellé, somme pondérée de Python 3.12.3 et somme indépendante par `math.fsum` | 1 242,8012478750002 | `0x1.36b347a52ac76p+10` |

L’arrondi au plus proche privilégie le dernier bit pair en cas d’égalité. L’addition intermédiaire du lecteur a déplacé l’arrondi final d’une unité du dernier rang. La multiplication par 2 et la division par 4 sont exactes à cette échelle. Le [correctif du lecteur](arrondi26.patch) additionne les trois termes par `math.fsum` avant la division. Le modèle, les fenêtres, les poids, les seuils, les comparaisons et les résultats enregistrés restent inchangés. Chaque champ numérique horaire reste comparé à l’identique. Aucune tolérance nouvelle n’est introduite.

## Relecture séparée

Conserver le lecteur scellé ainsi que le premier échec. La correction a été préparée après ouverture des résultats. Elle s’applique exclusivement à une copie extérieure au gel. Le [test synthétique](../../../scripts/forecast-d03/arrondi/test_arrondi26.py) reconstruit 72 quartiles pondérés par calcul rationnel sur douze jours simulés. Le lecteur initial échoue dès le 10 janvier 2025 à 19 h UTC du cas synthétique. Le lecteur corrigé vérifie ces 72 heures et refuse une valeur déplacée d’un seul flottant vers le haut ou vers le bas.

Depuis la racine du dossier gelé, définir `HIST`, `NEW` et `PROOF` comme dans le [protocole initial](protocole26.md). Fournir dans `AJOUT` le chemin absolu de la copie contenant ce complément. Le répertoire `PROOF` contient déjà les prédictions, les scores et le manifeste initial. Utiliser Python 3.12.3 comme pour la première lecture.

```bash
set -eu
D=docs/testing/forecast-d03
S=scripts/forecast-d03
echo "a24585c6f7cf7ea84be9824cc67ca9e8bda72418bd45118b5602ca6caf8ed6cb  $D/freeze26.sha256" | sha256sum -c
sha256sum -c "$D/freeze26.sha256"
copie=$(mktemp -d)
patch --batch -o "$copie/audit26_arrondi.py" "$S/audit26.py" < "$AJOUT/$D/arrondi26.patch"
echo "b217341600afa4aa51324fb5ba58a62b408a3aa1cc0e33061f18eed21e49e04e  $copie/audit26_arrondi.py" | sha256sum -c
export PYTHONPATH="$copie:$PWD/$S"
python3 -B -m unittest discover -s "$AJOUT/$S/arrondi" -p test_arrondi26.py
code=0
python3 -B "$copie/audit26_arrondi.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run" > "$copie/rapport26-arrondi.md" || code=$?
echo "$code" > "$copie/statut"
echo "$copie"
test "$code" = 0 || test "$code" = 1
test -s "$copie/rapport26-arrondi.md"
```

Le contrôle local d’arrondi ne suffit pas à valider les 72 960 prévisions. Seule la relecture complète permet d’interpréter le verdict statistique. Conserver son code, le rapport, les empreintes des deux lecteurs et celles des fichiers lus avec les preuves de la première tentative.
