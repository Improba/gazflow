# Campagne ODRÉ sur une conduite fictive

Le lot A02 couvre les cas R03 et R06 du [plan d’implémentation](../../../../plans/plan-implementation-simone.md). Les consommations ODRÉ donnent la forme de la demande à imposer à une conduite fictive. Les pressions, débits et stocks de cette conduite sont simulés. Les quatre régimes constants disposent d’une solution analytique indépendante. Le test transitoire vérifie la restitution sur les pas acceptés.

## Sources et extraction

Extraction des deux exports ODRÉ le 16 décembre 2026, statut « Définitif » et dates en `Europe/Paris`. La [Licence Ouverte 2.0](https://www.data.gouv.fr/pages/legal/licences/etalab-2-0) s’applique aux données ODRÉ redistribuées ici. Le [manifeste](manifest.json) donne producteurs, identifiants, adresses d’export, empreintes et comptages. Les valeurs d’énergie du [CSV](profils.csv) conservent la précision du texte source.

| Profil | Date source | Colonnes dans l’ordre de l’export | Sélection sur 2025 | Source |
|---|---|---|---|---|
| `hiver` | 14 janvier | 06 h à 05 h | Maximum du total journalier publié | [Distribution, NaTran et Teréga, filtre NaTran](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) |
| `ete` | 16 août | 06 h à 05 h | Minimum du total journalier publié | [Distribution, NaTran et Teréga, filtre NaTran](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) |
| `rampe` | 14 mars | 00 h à 23 h | Plus grand écart absolu entre deux colonnes consécutives du même jour | [Centrales à cycle combiné, NaTran, libellé GRTgaz dans l’export](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/) |

La recette exclut les données incomplètes et, par prudence, les 29 et 30 mars ainsi que les 25 et 26 octobre. Les trois profils éligibles sélectionnés ont chacun 24 valeurs complètes. On rebase chaque série séparément à `t = 0` sur sa première colonne. On calcule le facteur sans dimension `Eᵢ / moyenne(E)` sur les 24 énergies en MWh PCS à 0 °C. Le débit soutiré de la conduite vaut `12 × facteur` en kg/s et devient une injection négative pour l’API. Il s’agit d’une mise à l’échelle de la forme de demande. La consommation agrégée n’est jamais convertie physiquement en masse.

| Profil | Somme des colonnes (MWh PCS) | Total journalier publié (MWh PCS) | Écart somme − total (MWh PCS) |
|---|---:|---:|---:|
| `hiver` | 1 610 554 | 1 610 565 | −11 |
| `ete` | 94 680 | 94 693 | −13 |
| `rampe` | 136 518,453494 | 136 518,453494 | 0 |

La normalisation utilise la somme des colonnes horaires. La demande prescrite intégrée vaut 1 036 800 kg sur la journée en paliers ou avec des transitions linéaires centrées de 10 min. Le lissage modifie la répartition à l’intérieur des heures.

Les fichiers proviennent de `GazFlow-banc-public.zip`. Les empreintes de l’archive et des entrées concernées figurent dans `manifest.json`. Les seules transformations des pièces du kit sont les fins de ligne LF dans le CSV versionné et l’extraction des quatre conduites de `attendus.json` avec leurs unités explicites. Le XML de conduite est repris à l’identique.

### Reconstituer la sélection

Depuis la racine du dépôt, disposer des exports historiques `consommations.csv` et `centrales.csv` dans le même dossier. Les URL de téléchargement exactes sont dans les champs `export_url` du manifeste. Les exports publics évoluent. La reconstruction refuse une empreinte différente de celle des exports historiques du 16 décembre 2026. La campagne et son contrôle rapide utilisent l’extrait versionné.

```sh
ODRE=docs/testing/corpus/synthetic/odre
python3 "$ODRE/reconstruire-profils.py" /chemin/vers/exports > /tmp/odre-profils.csv &&
cmp /tmp/odre-profils.csv "$ODRE/profils.csv"
```

### Inventaire F0

Pour R03, l’observable indépendante disponible ici est la pression aval calculée en Pa absolus sur quatre équilibres de la conduite, avec le débit massique à l’amont comme second contrôle. Pour R06, on compare les pressions aux pas acceptés et les états complets aux mêmes instants dans les deux restitutions. L’extrait ODRÉ porte seulement sur les sollicitations. Les sources suivantes complètent le recensement pour la future référence dynamique de B05.

| Piste | Contenu et décision pour A02 |
|---|---|
| [TRR154, données transitoires](https://www.trr154.fau.de/transient-data/) et [rapport du corpus](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf) | Les fichiers `.bcd` décrivent les conditions aux limites et les fichiers `.state` l’état initial. Voir le [corpus opérationnel](../../README.md) pour GasLib-11. Ces données ne donnent pas la pression aval de la conduite ODRÉ. Aucune nouvelle acquisition A02. |
| [morgen v1.2, DOI 10.5281/zenodo.7157808](https://zenodo.org/records/7157808) et [modèles de référence](https://github.com/mpimd-csc/morgen) | Le cas Cha09 constitue une piste de calcul numérique indépendant à paramètres alignés. Aucun candidat de cette bibliothèque n’entre dans les attentes A02. |
| [GasTranSim.jl](https://github.com/kaarthiksundar/GasTranSim.jl) | Simulateur indépendant qui pourra servir après mise en correspondance du modèle, des conditions et de la discrétisation. Aucun résultat de ce code n’entre dans les attentes A02. |

## Quatre équilibres calculables

La conduite horizontale mesure 20 km, avec 0,4 m de diamètre et 10 µm de rugosité. À l’amont, on impose 5 MPa absolus. Gaz parfait isotherme à 288,15 K avec `R = 518 J/(kg K)`, frottement de Nikuradse et convection désactivée. L’intégrale stationnaire s’écrit `p₂² = p₁² − λ(L/D) RT q |q| / A²`, avec `A = πD²/4` et `λ = [2 log₁₀(3,7D/k)]⁻²`.

| Débit soutiré (kg/s) | Pression aval attendue (Pa absolus, arrondie) |
|---:|---:|
| 0 | 5 000 000,000 |
| 6 | 4 984 062,918 |
| 12 | 4 935 942,938 |
| 18 | 4 854 683,156 |

L’[oracle figé](attendus.json) conserve les valeurs non arrondies du kit. Le contrôle hors ligne les recalcule sans GazFlow. Sur les dix pas acceptés jusqu’à 600 s, le contrôle API compare la pression aval à 0,01 Pa près et le débit à chaque extrémité à 10⁻⁶ kg/s près. Le débit à l’aval teste l’application de la condition imposée. L’aval en pression et l’amont en débit restent des sorties du calcul.

## Contrôle rapide

Python 3.10+ avec la bibliothèque standard, depuis la racine du dépôt.

```sh
python3 scripts/validate-odre.py
python3 docs/testing/corpus/synthetic/odre/test_odre.py -v
```

Le contrôle lit les empreintes, les unités, les profils et leurs axes, vérifie les intégrales des sollicitations et retrouve les quatre pressions analytiques. Les tests vérifient notamment le rejet des valeurs altérées, y compris si leur empreinte a été recalculée, ainsi que le rejet d’une pression relative déclarée à la place d’une pression absolue.

## Campagne complète

La CI nocturne exécute la commande suivante avec un conteneur dédié, sans port publié. La sortie standard est un rapport JSON à archiver en cas de succès.

```sh
docker compose run --rm --no-deps -T back sh /app/scripts/odre-nightly.sh "$(git rev-parse HEAD)" > /tmp/odre-a02.json
```

Pour piloter la campagne manuellement, démarrer un serveur isolé avec une base jetable. Le script importe la conduite et l’API enregistre les calculs dans cette base. Exemple sur le port local 3101, depuis la racine du dépôt.

```sh
docker compose run --rm --no-deps --build -p 127.0.0.1:3101:3001 \
  -e GAZFLOW_DB_PATH=/tmp/odre-a02.sqlite back \
  cargo run --locked -p gazflow-server --bin gazflow-back
```

Depuis la révision utilisée pour construire le serveur, lancer dans un autre terminal.

```sh
python3 scripts/validate-odre.py --api http://127.0.0.1:3101/api/v2 \
  --engine-revision "$(git rev-parse HEAD)" --output /tmp/odre-a02.json
```

La commande vérifie les quatre régimes, puis lance les 19 trajectoires complètes et les cinq restitutions réduites. Les dix pas des régimes constants et les trajets de 24 h doivent atteindre leur dernier instant. Les trajectoires partent de l’équilibre au premier débit et utilisent la grille du plan §6. Les cinq paires ont le même calendrier de sortie de 1 h à 24 h, avec un pas maximal de 60 s et une maille maximale de 1 000 m. L’identité du nombre de pas, de l’estampille et des états horaires est exigée. Le contrôle des résumés intégraux reste reporté jusqu’à leur exposition par l’API au lot A07.

Le témoin fixé est le profil des centrales du 14 mars 2025 en paliers, Euler implicite, 60 s et 1 000 m. Le contrôle exige un maximum aval à un pas interhoraire, strictement supérieur à toutes les valeurs horaires. Le kit à la révision `bf4d662` observait 5 007 245,593 Pa absolus à 7 260 s, avec un écart horaire de 7 245,841 Pa (72,458 mbar). Le rapport donne les valeurs réellement rejouées. Le résultat historique renseigne l’ordre de grandeur et le calendrier. Le maximum concerne les pas acceptés de la conduite fictive. La résolution entre ces pas et la précision physique sur un réseau réel restent hors du domaine de l’essai.

Le rapport JSON d’une campagne achevée indique la révision déclarée du serveur, les empreintes du corpus, les identifiants API, les états aux heures communes, les statuts, la couverture et les extrema. Il donne aussi les cumuls signé et absolu des défauts de stock signalés par le moteur. Ces cumuls sont des diagnostics enregistrés à chaque pas complet, avec un signe pour le premier et les valeurs absolues pour le second.
