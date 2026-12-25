# GasLib-582, comparer deux programmes quand le régulateur s'ouvre

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Les 581 dates de J2 coïncident à 100 s dans les fenêtres de bascule.
Le classement reste suspendu avec ce moteur.** La correction annoncée plus
bas a été faite et rejouée dans [report55](../report55/README.md). Le défaut de masse cumulé de la hausse
dépasse le seuil de 100 µg. Le tableau reprend les journaux bruts, et le
[contrôle indépendant](controle.json) complet confirme ce seul motif de refus.

| Programme | Pas acceptés | Reprises | Défaut cumulé J2 | Intégration |
|---|---:|---:|---:|---:|
| Maintien | 581 | 2 | 89,22 µg | 174,16 s |
| Hausse | 581 | 2 | 103,74 µg | 174,78 s |

Le [relevé](mesures.json) conserve les empreintes des pas et les cumuls
aux deux extrémités de J2. Les durées individuelles ont été mesurées
lors d'un rejeu simultané des deux programmes dans un conteneur limité
à deux CPU. Elles excluent la recherche des fenêtres et la préparation.

## Ce que conclut le contrôle complet

Le lecteur indépendant relit J1, les deux réalisations et les 48 h. Les
dates, les régimes, le service aux 129 sorties, le stock final et les
bilans sur 48 h passent. Aucun écart de livraison n'apparaît entre les
deux programmes. Le défaut de J2 est recalculé à partir des conduites.

| Défaut J2, en µg | Maintien | Hausse | Seuil |
|---|---:|---:|---:|
| Grille à 100 s | 89,22 | **103,74** | 100 |
| Grille à 90 s | **106,73** | **113,67** | 100 |

La grille à 90 s ne lève donc pas le refus. L'écart vient des conduites
(104,83 µg sur la hausse à 100 s, contre −1,08 µg aux nœuds). Les défauts
sont positifs pour 377 pas sur 581 et ne se compensent pas. Le cumul représente 3 × 10⁻¹⁵ du stock, soit
une trentaine d'arrondis unitaires en double précision. **Le seuil n'est pas
modifié et aucun programme n'est classé.** Une piste serait de
reporter le défaut d'un pas sur le suivant dans l'équation de continuité,
puis de rejouer toute la campagne avec ce nouveau schéma.

Un premier passage s'arrêtait sur les trois premières heures de J2.
Le témoin de [replan50](../replan50/README.md) précède la
[somme compensée des échanges](../bilan52/README.md), qui modifie les trois
colonnes de bilan de chaque pas. Le lecteur compare désormais tous les
autres champs, identiques entre les deux moteurs sur ces 72 pas. Les
colonnes de bilan sont recalculées séparément.

## Ce qui change au retour à la consigne

Avec la [pointe décalée de 6 h à 9 h](../replan50/README.md), les deux
programmes de J2 ont 578 pas acceptés et deux reprises. Les instants
diffèrent au retour de `controlValve_6` en régulation. Les demandes
journalières concordent, mais ces journaux ne prouvent pas que chaque
sortie reçoit le même débit à chaque instant de calcul. Le
[bilan compensé](../bilan52/README.md) n'a pas levé ce refus.

Le [module Rust](../../../../../back/crates/gazflow-study/src/planning/regimes.rs)
utilise les premières observations d'un nouveau régime dans **tous** les
programmes. Il découpe la journée en fenêtres de durée fixe et subdivise
les fenêtres où une bascule a été observée, ainsi que celle qui suit
chacune d'elles. Chaque nouvelle date impose un arrêt de l'intégrateur
sur la commande d'origine. On calcule les deux trajectoires depuis
l'archive de minuit. On n'interpole aucun état hydraulique.

La fenêtre supplémentaire couvre le redémarrage du solveur. Un premier
essai à 100 s sans cette précaution donne **580 pas pour le maintien et
579 pour la hausse**. Après 127 200 s depuis le début de J1, le maintien
avance de 100 s et la hausse de 150 s. Avec la fenêtre supplémentaire,
les deux programmes passent par 127 300, 127 400 et 127 500 s. La grille
est refusée si les dates acceptées divergent encore.

## Ce que vérifie le contre-calcul

Le [lecteur Python](verifier.py) construit les dates attendues en balayant
la journée à partir du [relevé antérieur](../replan50/grille.json).
Il vérifie toutes les commandes ajoutées sur leurs segments d'origine,
puis réutilise les contrôles C12 sur les données XML, les pressions,
les débits, la station et les 278 conduites. À chaque pas, il compare
la pression disponible en aval des pertes à la consigne de
`controlValve_6`. Les autres régimes doivent rester inchangés. Pour la
station, l'échelle de normalisation du résidu peut changer d'une unité
d'arrondi à minuit. On contrôle sa positivité séparément du mode, de
la consigne et de l'équation active.

Les dates de J1, les choix de minuit et les trois premières heures de
J2 doivent conserver leurs empreintes. Les deux pas de reprise sont
comptés dans les étages tentés. Le service reste contrôlé à 10⁻⁸ kg/s
par client et par pas, puis à 10⁻⁶ kg par client et par heure. Chaque
bilan de masse sur J1, J2 et 48 h conserve ses trois contrôles à 10⁻⁷ kg.
Le stock final doit retrouver au moins le niveau initial en masse et en
énergie PCS. On confronte les achats nets de variation de stock au
combustible. Le prix de base reste 0,50 €/kg, avec majoration de 3 à 9 h.
Un défaut de bilan suspend le classement de la grille concernée.

## Reproduire

Les [tests rapides](test_regimes.py) fonctionnent sans données GasLib.
Dans le conteneur backend, depuis `back/`, exécuter les commandes suivantes.

```sh
cargo test --locked --offline -p gazflow-study --lib planning
cargo test --locked --offline -p gazflow-study --test multi_period_planning --test planning_service
python3 -B -m unittest discover -s /app/docs/science/validation/planning/regimes54 -v
```

Pour le rejeu long, reprendre [la construction du banc et des archives](../replan50/reproduction.md).
Conserver le stationnaire `/steady`, la référence `reference150` sous
`/archive` (journaux J1, archives, plans, décision) et les entrées GasLib
dans `back/dat`. Dans une copie jetable du dépôt, partir du fichier
`replan50b.rs` généré dans cette procédure. Depuis la racine de la copie,
créer le seul exemple supplémentaire.

```sh
set -eu
src=back/crates/gazflow-io/examples
p=docs/science/validation/planning/regimes54
test ! -e "$src/replan54.rs"
patch --batch --fuzz=0 -s -o - "$src/replan50b.rs" < "$p/replan54.patch" > "$src/replan54.rs"
```

Dans le conteneur backend avec deux fils Rayon, depuis `back/`, monter
un répertoire de résultats neuf sous `/out`. L'exemple du banc importe
le module de planification par son chemin pour éviter une dépendance
circulaire entre les bibliothèques `gazflow-io` et `gazflow-study`.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
cargo build --offline --locked --release -p gazflow-io --example replan54
p=/app/docs/science/validation/planning/regimes54
for GRID in 100
do
  export GRID
  mkdir "/out/$GRID"
  target/release/examples/replan54 /steady actual_hold /archive/truth/actual.json > "/out/$GRID/actual_hold.jsonl" &
  maintien=$!
  target/release/examples/replan54 /steady actual_quarter /archive/truth/actual.json > "/out/$GRID/actual_quarter.jsonl"
  wait "$maintien"
  code=0
  python3 -B "$p/verifier.py" "/out/$GRID" /archive /steady dat "$GRID" > "/out/rapport$GRID.json" || code=$?
  test "$code" = 1
  test -s "/out/rapport$GRID.json"
  echo "Grille $GRID s, code du contrôle $code"
done
```

Pour reproduire uniquement le refus exploratoire à 100 s, travailler dans
une autre copie jetable. Depuis la racine, avant de compiler le banc,
appliquer [la variante sans fenêtre supplémentaire](sans_garde.patch).
Lancer uniquement les deux calculs avec `GRID=100`. Ajouter `--pilot` à
la commande de vérification. Le contrôle doit s'arrêter au premier pas
décalé, sans classement.

```sh
f=back/crates/gazflow-study/src/planning/regimes.rs
patch --batch --fuzz=0 -s "$f" < docs/science/validation/planning/regimes54/sans_garde.patch
```

## Limites

Les fenêtres sont connues après un premier rejeu. Ce calcul compare des
décisions déjà gelées. Il ne prédit pas l'instant physique d'une bascule.
Le module traite des commandes par paliers ou rampes, sans événements
conditionnels, limites à gauche séparées ou changements de composition.
Il accepte au plus 100 000 dates supplémentaires avant fusion avec les
commandes. Le solveur garde la responsabilité du plancher de Courant
inverse, voisin de 82 s ici.

L'essai porte sur deux plans, une demande synthétique et une station
active. Les capteurs et les prix sont fictifs. Il ne démontre ni
l'optimalité d'un programme, ni l'accord avec des mesures en exploitation
ou avec SIMONE.
