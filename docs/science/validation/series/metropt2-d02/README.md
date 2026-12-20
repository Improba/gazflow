# D02 · Pression et débit masqués sur MetroPT2

**Le témoin de pression montre un échec d’estimation hors ligne aux seuils fixés. Le débit publié ne varie dans aucun des huit extraits sélectionnés.** L’expérience teste deux capteurs masqués simultanément sur un module d’air comprimé instrumenté du métro de Porto. Elle apporte une mesure indépendante de H₂-SimNet pour la pression sur ce module. Le témoin reste insuffisant pour qualifier l’estimation de débit variable ou l’état d’un réseau de transport de gaz. [Dépôt primaire MetroPT2 v2](https://doi.org/10.5281/zenodo.7766691) · [Description de l’instrumentation, §2](https://link.springer.com/article/10.1007/s41060-026-01039-3)

## Résultat réservé

Le [protocole](protocole.md) fixe le masquage de `TP3`, la pression du panneau, et du débitmètre `Flowmeter`. La pression du compresseur, la température de l’huile et le courant du moteur au même instant sont les seules entrées. Le modèle a été ajusté sur 9 426 lignes. Les intervalles ont été calibrés sur 6 253 autres lignes. Le test comprend trois blocs, les 21 mai, 13 juin et 5 juillet 2022, soit 9 305 dates et 9 302 comparaisons communes à la persistance. Aucun intervalle supérieur à 2 s n’a été observé à l’intérieur des huit blocs. Les dates ont été conservées avec la précision et la référence temporelle du fichier.

| Cible | MAE de l’estimateur | MAE de la persistance | MAE de la référence fixe | Intervalle, demi-largeur | Couverture |
| --- | ---: | ---: | ---: | ---: | ---: |
| `TP3` | 0,29736 bar | 0,29690 bar | 0,50196 bar | 0,55591 bar | 8 166/9 305 (87,76 %) |
| `Flowmeter` | 0 m³/h | 0 m³/h | 0 m³/h | 0 m³/h | 9 305/9 305 (100 %) |

La référence fixe est la médiane de la cible sur l’ajustement. La persistance reprend l’estimation précédente lorsqu’elle date d’au plus 2 s. Les MAE du tableau partagent les mêmes dates. La pression améliore la référence fixe et échoue à battre la persistance sur chacun des trois blocs. Elle échoue au seuil de couverture de 90 % sur l’ensemble. Le biais vaut −0,108 bar et le p95 d’erreur absolue 0,762 bar. La couverture tombe à 76,5 % dans le premier bloc de test, contre 94,2 % et 92,9 % dans les deux suivants. La pression mesurée du panneau varie de 8,006 à 10,146 bar au test. Le débit mesuré est constant à **0,25 m³/h** sur les 24 984 dates lues, y compris les phases d’ajustement, de calibration et de test. L’origine physique de ce plateau reste indéterminée. La couverture de 100 % et l’erreur nulle décrivent cette valeur constante. Le critère strict de MAE échoue pour le débit. [Résultats et empreintes des trois blocs](resultats.json)

Une validation sur régime variable demande des chroniques dans lesquelles le débit mesuré varie sur des blocs suffisamment séparés. Les blocs de cette expérience ont été fixés sans filtrage sur les valeurs de débit ni sur les rapports d’incident. Les intervalles sont empiriques. Leur couverture dépend des régimes et de l’autocorrélation. Les métadonnées consultées donnent les unités bar et m³/h. Elles laissent ouverte la référence absolue ou relative des pressions et les conditions du volume publié. [Articles des auteurs, description des capteurs](https://link.springer.com/article/10.1007/s41060-026-01039-3)

## Provenance et rejeu

Bruno Veloso, João Gama, Rita Ribeiro et Pedro Pereira, *MetroPT2: A Benchmark dataset for predictive maintenance*, v2, 18 juillet 2022, CC BY 4.0. Huit plages de 512 Kio ont été téléchargées le 20 décembre 2026, soit 4 Mio. Chaque requête vérifie le code HTTP 206, les bornes, la taille et la longueur totale déclarée. Les empreintes portent sur les plages réellement reçues. Le MD5 du fichier complet est fourni par Zenodo. [Fichier primaire MetroPT2.csv](https://zenodo.org/records/7766691/files/MetroPT2.csv?download=1) · [Métadonnées et sommes publiées](https://zenodo.org/api/records/7766691) · [Licence CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)

Le modèle et ses seuils ont été scellés le 20 décembre 2026 à 10:32:02 UTC avant acquisition des plages réservées, terminée à 10:32:12 UTC. Le prédicteur a lu les seules entrées masquées depuis un répertoire dédié. Ses résultats ont été scellés à 10:32:23 UTC avant notation. Les empreintes locales rendent ces étapes vérifiables. Quatre tests vérifient le masquage, les contraintes temporelles, les refus et les calculs élémentaires. Un rejeu dans un dossier neuf a reproduit à l’octet près le modèle, le manifeste, les observations masquées, les cibles, les prédictions et le verdict. Une empreinte de prédictions erronée a été refusée avant la lecture des cibles. Le calcul utilise un fil Python standard. Les exports bruts sont des entrées locales du rejeu. [Scellé avant ouverture](avant-ouverture.sha256) · [Scellé avant notation](avant-notation.sha256)

Dans un dossier de rejeu neuf, avec `estimation.py`, `protocole.md`, `fetch.sh` et `test_estimation.py`. Réutiliser les fichiers `plage-*.csv` déjà téléchargés si disponibles.

```sh
python3 -B -m unittest -v
# Pour acquérir les entrées si elles manquent.
bash fetch.sh ajuster
nice -n 18 python3 -B estimation.py ajuster
modele=$(sha256sum modele.json | cut -d ' ' -f 1)
sha256sum protocole.md estimation.py modele.json fetch.sh
# Pour acquérir les entrées réservées si elles manquent.
bash fetch.sh tester
nice -n 18 python3 -B estimation.py preparer --modele-sha256 "$modele"
mkdir prediction
cp modele.json manifeste-test.json observations.json prediction/
(cd prediction && nice -n 18 python3 -B ../estimation.py predire --modele-sha256 "$modele")
cp prediction/predictions.json predictions.json
predictions=$(sha256sum predictions.json | cut -d ' ' -f 1)
nice -n 18 python3 -B estimation.py noter --modele-sha256 "$modele" --predictions-sha256 "$predictions"
```

La notation renvoie le code `1` et écrit `resultats.json` pour ce résultat négatif. Le code `2` indique un dossier incompatible ou incomplet. Pour pouvoir retrouver le plateau de débit, le lecteur permet de relire les valeurs des huit plages, sans influer sur l’estimation.

```sh
python3 -B - <<'PY'
from estimation import FIT, CAL, TEST, read_blocks
for group in [FIT, CAL, TEST]:
    groups, _, _ = read_blocks(group)
    flow = [target[1] for rows in groups.values() for _, _, target in rows]
    print(len(flow), min(flow), max(flow))
PY
```
