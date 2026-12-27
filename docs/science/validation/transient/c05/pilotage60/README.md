# GasLib-4197, classes locales et restitution automatique

Deux essais numériques partent de la nomination chaude 1590 en relaxation
thermique. Le [protocole](../../../../../plans/qualification-60.md) sépare
l'effet du regroupement à commandes fixes et la restitution à commande
variable. La géométrie et la nomination sont publiques. L'état de départ,
les consignes et le profil de la journée sont construits. Les écarts
mesurent une sensibilité numérique, sans référence de pression terrain.

## Front de composition à commandes fixes

La [série précédente](../fenetre59/README.md) fournit les témoins à
largeur de classe 0,001 et 0,0001. Le [sélecteur](corridor.py) retient
les huit nœuds où l'écart horaire dépasse 5 Pa à 75 s. Il remonte les
débits du permanent par temps de transit croissant. Le coût d'une
conduite est sa masse initiale estimée par le volume et la moyenne des
masses volumiques de ses mailles, divisée par le débit massique absolu.
Les liaisons sans volume ont un coût nul. Les débits nuls sont exclus.
On inclut toute conduite dont l'aval est atteint avant la durée choisie.
Les inversions ultérieures peuvent déplacer la zone sensible.

Un premier essai sur six heures de transit retient 32 conduites parmi
3 537. Après quatre dépassements à 11 h au pas de 75 s, la sélection
est étendue à une journée de transit, soit 120 conduites. Le seuil ne
change pas. Sur les conduites retenues, la largeur vaut 0,0001.
Elle reste à 0,001 ailleurs. La capacité de 8 192 parcelles par conduite
ne varie pas. La sélection est fixée avant les nouveaux calculs et reste
identique sur les deux grilles. Les résultats des deux témoins étaient
déjà connus. Il n'y a pas de validation en aveugle.

Le [contrôle](controle.py) lit les 24 sorties sur 4 197 nœuds par paire,
y compris ceux à pression figée. Il compare séparément les classes à
pas fixé et les pas à classes fixées. Le seuil strict de 5 Pa porte sur
le maximum horaire. Une largeur uniforme de 0,0001 conserve une erreur
de discrétisation inconnue. Les maxima entre deux observations peuvent
être plus grands.

| Sélection | Écart aux classes fines à 75 s (Pa) | À 37,5 s (Pa) | Écart entre pas (Pa) | Pic de parcelles à 37,5 s | Durées à 75 puis 37,5 s (s) |
|---|---:|---:|---:|---:|---:|
| [0,001 partout](../fenetre59/resultats.json) | 10,656 | 10,866 | 3,561 | 31 218 | 730 / 1 124 |
| [32 conduites](front-resultat.json) | 5,190 | 3,605 | 3,556 | 32 441 | 786 / 1 233 |
| [120 conduites](amont-resultat.json) | 1,874 | 1,940 | 3,387 | 44 638 | 1 074 / 1 579 |
| 0,0001 partout | Référence | Référence | 3,397 | 174 623 | 2 842 / 3 632 |

Avec 120 conduites, les maxima par rapport aux classes fines se déplacent
de la sortie 704 à la sortie 186, respectivement à 6 h et 17 h. Entre les
deux pas, le maximum se produit au nœud 2099 à minuit. Les trois maxima
passent le seuil de 5 Pa. À 37,5 s, le nombre maximal de parcelles sur
le réseau baisse de 74,4 % par rapport aux classes fines uniformes.
Ces temps sont des mesures isolées sur un poste partagé. Les témoins
uniformes proviennent de la série précédente. Le gain de précision
par rapport à la largeur intermédiaire augmente le coût, et l'objectif
de 300 s par journée reste hors d'atteinte sur ces passages.

## Pression de fin de journée à classes uniformes

Le [pilote](../../../../model/stock60.md) vise le stock initial en
modifiant seulement la dernière consigne de pression de `source_11`.
Toutes les journées emploient la largeur uniforme de 0,001. Les
23 premières heures doivent rester identiques sur les essais à 75 s.
Le [lanceur](regler.py) transmet chaque journée au contrôleur Rust après
relecture. Il lui demande l'essai suivant et ne fournit aucune pente
historique. Le contrôleur exige un rejeu identique de la proposition retenue
puis un autre calcul à 37,5 s sans nouvelle correction. Les empreintes
portent sur les observations, hors durée et mémoire.

Le [contrôle partagé](../relaxation57/controler.py) vérifie les entrées,
le permanent et 23 284 contrôles initiaux, le calendrier, les heures
imposées et les pas acceptés. À chaque pas, il relit les compteurs de
limites du moteur et cinq débits, et recalcule le bilan de masse.
Les 100 728 pressions sont aussi confrontées aux limites hors du moteur.
La variation du stock est distincte du défaut de conservation. Une
journée incomplète ou une preuve incohérente interrompt la campagne.

Le [registre des huit journées](stock.json) contient les observations,
les propositions et les décisions. Le stock initial est de
33 378 787,704621 kg. Les deux sensibilités mesurées valent 1,296119
puis 1,293256 kg/Pa.

| Étape | Plafond (s) | Écart à la pression de référence (Pa) | Variation de stock (kg) |
|---|---:|---:|---:|
| Témoin | 75 | −9 618,409962 | −1 330,794304 |
| Sonde | 75 | −9 608,791552 | −1 318,327701 |
| Première proposition | 75 | −8 591,656666 | −1,451416 |
| Sonde basse | 75 | −8 601,275076 | −13,890762 |
| Sonde haute | 75 | −8 582,038256 | +10,987371 |
| Seconde proposition | 75 | −8 590,534370 | −0,000011 |
| Confirmation | 75 | −8 590,534370 | −0,000011 |
| Vérification à pas fin | 37,5 | −8 590,534370 | −0,759551 |

La pression finale passe de 5 576 706,590 à 5 577 734,466 Pa absolus.
Le défaut de bilan reste sous 1,35 × 10⁻⁸ kg. La variation de stock à
pas fin respecte le seuil de 1 kg. Les huit intégrations cumulent
7 729,7 s, hors permanent, écriture et relecture. Le délai de 300 s
par journée n'est jamais atteint. Ce transfert d'une grille à l'autre
ne démontre pas la faisabilité de la rampe sur une source réelle.
L'adaptateur de recherche est partagé avec le pilote multisource.
Le banc utilise un exécutable dédié pour l'amorce et l'instrumentation.

## Reproduire

Le [manifeste](lanceurs.json) identifie les binaires utilisés. Le
simulateur de stock `sources59` est construit sur `f8748cbd`. La
variante `front60` ajoute à cette base le fichier de transport du
lot 60 et la sélection locale du lanceur. Cette isolation maintient
le même moteur pour les anciennes et nouvelles classes. Le pilote
`stock60` est compilé avec le profil `validation` du lot 60. Il a
recalculé les décisions à partir des journées existantes à l'identique.
Les commandes suivantes utilisent le code réuni du lot 60. La politique
Newton par défaut y est Auto, avec repli en référence sur ce banc.
Les empreintes des binaires dépendent de la compilation.

Dans une copie jetable, préparer `sources59.rs` comme dans la
[recette précédente](../fenetre59/README.md#reproduire), puis ajouter
l'instrumentation locale à la racine du dépôt.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/front60.rs" "$e/sources59.rs" < "$d/pilotage60/front.patch"
```

Dans le conteneur backend sous le [budget CPU](../../../../../testing/cpu-budget.md),
monter les données sous `/app/back/dat`, les deux entrées
`i1590.json` et `i1590-seed.json` sous `/evidence/reference/s2/inputs`.
Pour les classes, placer les quatre témoins `milieu75.json`, `milieu37.5.json`,
`fines75.json`, `fines37.5.json` sous `/evidence`. On peut les recalculer
selon la recette du lot 59. Les empreintes de trajectoire exigent alors
le même résultat numérique, hors temps et mémoire.

```bash
set -eu
cd /app/back
d=/app/docs/science/validation/transient/c05
out=/evidence
in=$out/reference/s2/inputs
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 GAZFLOW_MAX_THREADS=2 CARGO_BUILD_JOBS=2
export RUSTFLAGS="-C target-cpu=native"
cargo build --release --locked -p gazflow-io --example sources59 --example front60
cargo build --release --locked -p gazflow-study --example stock60
b=target/release/examples
python3 -B "$d/pilotage60/regler.py" dat "$out" "$b/stock60" --simulate "$b/sources59" > "$out/stock.json"
for depth in 6 24
do
  if [ "$depth" = 6 ]; then prefix=front; selection=choix; else prefix=amont; selection=amont; fi
  python3 -B "$d/pilotage60/corridor.py" dat "$out" "$out/$selection.json" "$depth"
  for h in 75 37.5
  do
    SELECTION=$out/$selection.json CLASSES=intermediaire STOCKAGE=thermal_relaxation PAS_MAX=$h \
      "$b/front60" --nomination nomination_hot_1590.scn "$in/i1590.json" "$in/i1590-seed.json" \
      "$out/$prefix$h.json" - jour-strict "$d/isolement55/1590act.json"
  done
  python3 -B "$d/pilotage60/controle.py" dat "$out" --hours "$depth" > "$out/$prefix-resultat.json" || {
    test "$depth" = 6
    python3 -c 'import json,sys; sys.exit(json.load(sys.stdin)["passed"] is not False)' < "$out/$prefix-resultat.json"
  }
done
```

Sans `--simulate`, le lanceur du stock relit uniquement les journées
existantes et recalcule les décisions. Utiliser un dossier vierge de
résultats pour tester un autre exécutable. Les scripts ne déduisent pas
la réussite du seul code de sortie du simulateur.
Le contrôle à six heures doit rendre un rapport négatif. Le journal
des journées de stock à 75 s signale un pivot nul de la factorisation
creuse après 11 475 s simulées. Le [noyau](../../../../../../back/crates/gazflow-core/src/linalg.rs)
intercepte l'échec de cette tentative. Les contrôles portent sur les
pas acceptés jusqu'à 86 400 s.

## Contrôle croisé sans nouvelle correction

Après la campagne à classes uniformes, imposer la commande retenue
aux 120 conduites affinées, aux deux pas. Le [contrôle](combiner.py)
exige un historique inchangé jusqu'à 23 h par rapport au témoin avec
les mêmes classes et la même grille. Il garde les seuils de 0,05 et
1 kg ainsi que celui de 5 Pa entre les deux grilles temporelles. Le
champ `width_effect` quantifie l'écart par rapport aux classes uniformes
de 0,001, qui sont plus grossières. Il ne fait pas partie du verdict.
Cette expérience ne relance pas le réglage de la pression.

Le [résultat combiné](combine.json) donne −0,041814 kg à 75 s et
−0,809424 kg à 37,5 s. Le maximum temporel atteint 3,793 Pa au nœud
2099 à minuit. Les deux historiques antérieurs à la rampe sont conservés.
Les écarts par rapport au réglage **plus grossier** restent de 10,635
et 10,844 Pa à 14 h, soit avant la modification de la consigne. Les
comparaisons à la référence fine portent sur le programme initial.
Les deux journées combinées demandent 1 169 puis 1 556 s.
Le dernier rejeu à 75 s (`frontfinal`, mêmes sources de lanceur que
`front60`) intègre aussi les modifications de Newton et de la thermique.
Il reproduit le permanent et l'empreinte complète de la journée à
l'identique, hors temps et mémoire.

```bash
python3 -B -c 'import json,sys; print(json.dumps(json.load(sys.stdin)["day"]["actions"]))' \
  < "$out/05-proposal.json" > "$out/act-retenu.json"
for h in 75 37.5
do
  SELECTION=$out/amont.json CLASSES=intermediaire STOCKAGE=thermal_relaxation PAS_MAX=$h \
    "$b/front60" --nomination nomination_hot_1590.scn "$in/i1590.json" "$in/i1590-seed.json" \
    "$out/combine$h.json" - jour-strict "$out/act-retenu.json"
done
python3 -B "$d/pilotage60/combiner.py" dat "$out" > "$out/combine.json"
```
