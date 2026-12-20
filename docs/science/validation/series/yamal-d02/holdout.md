# Yamal D02, nouvelle trajectoire réservée

Le nouvel essai réutilise le [propagateur figé](propagation-protocole.md)
après son développement sur GasTranSim. La référence est ici une
simulation synthétique GazFlow. L’indépendance porte sur la trajectoire.
Les équations physiques et les caractéristiques de la conduite restent
communes aux deux modèles. Aucune conclusion de terrain.

## Contrat et séparation

Le générateur remet uniquement à l’évaluateur privé **un objet JSON** de
même structure qu’une ligne du banc de reprise. Le champ `samples`
contient 59 états de 2 880 à 86 400 s inclus, séparés de 1 440 s. Le
lecteur accepte aussi 60 états et une autre origine non négative. Chaque
état contient `time_s` et deux tableaux de 122 valeurs strictement
positives et finies, `pressure_pa_abs` en Pa et `mass_flow_kg_s` en kg/s
selon l’orientation de 1 vers 2. La section j est à j × 122/121 km.
L’évaluateur refuse une ligne de calcul en erreur. La qualité numérique,
la géométrie, le sens et l’origine de la référence restent à contrôler
séparément par le générateur. Aucune autre métadonnée de la trajectoire
n’est communiquée au propagateur.

L’indice 0 est celui du premier état fourni. L’horloge d’entrée de
l’estimateur commence à 1 440 s. L’évaluateur conserve le temps physique
des maxima. Les [canaux et perturbations](protocol.json) restent les
mêmes. Chaque ligne d’entrée comporte `time_s` et `readings`, qui ne
contient que les lectures p0, p40, p81, p121, q0, q81 et q121 disponibles.
Les six séries intérieures aux sections 20, 60 et 101 sont masquées dès
la première date. L’état initial n’est donc pas fourni. Le propagateur
ne reçoit ni chronologie des commandes ni profil de référence.

La graine devient `yamal-d02/holdout-01`. Pour l’indice i et le canal k,
prendre les 64 premiers bits de SHA-256 de `yamal-d02/holdout-01/i/k`
en grand-boutiste, divisés par 2⁶⁴. Le bruit uniforme centré a pour écart
type 250 Pa ou 0,12 kg/s. Ajouter 75 kPa à p40 de 29 à 43 inclus.
Toutes les pressions manquent à 24 et 25, tous les débits à 49.

## Décision avant notation

Sur 59 lignes, exiger 57 restitutions par cible, les refus 25 et 49,
l’âge correct de la dernière pression, les quinze alarmes p40 sans autre
alarme et un défaut maximal de stock du propagateur de 10⁻⁵ kg. Sur les
55 dates disponibles aux trois calculs, la MAE de chaque cible doit être
strictement inférieure au maintien de l’estimation instantanée disponible
strictement avant la date courante. Sur les 57 restitutions de chaque
cible, exiger un maximum de 5 000 Pa ou 0,5 kg/s et une couverture
minimale de 90 %. Aucune fenêtre de rampe du cas initial n’est importée.
Conserver un verdict négatif sans nouvelle sélection de trajectoire.

## Commandes

Depuis la racine, utiliser Python 3.12 standard et remplacer les chemins
absolus d’exemple. Le [scellement](holdout.sha256) des cinq sources a
pour SHA-256 `13fbaadc9c1ae69d9c0563b2ab1a78efcfe799d228114dab3d0119a0925b9a81`.
Créer un dossier de résultats neuf. Enregistrer les empreintes imprimées
à chaque phase hors de ce dossier.

```sh
D=docs/science/validation/series/yamal-d02
F=/results/holdout
T=/private/trajectory.json
mkdir "$F"
(cd "$D" && sha256sum --check holdout.sha256)
python3 -B -m unittest discover -s "$D" -p test_holdout_yamal.py -v
MANIFEST=$(python3 -B "$D/holdout.py" prepare "$F" --trajectory "$T")
printf '%s\n' "$MANIFEST"
```

Pour la phase de prédiction, fournir seulement `estimate.py`,
`propagate.py` et le flux d’observations. Le manifeste ne fait pas partie
des entrées de l’estimateur. Séparer les volumes si l’on veut une preuve
d’isolement supplémentaire. Les empreintes vérifient l’intégrité des
fichiers et ne démontrent pas à elles seules cet isolement.

```sh
time python3 -B "$D/propagate.py" < "$F/observations.jsonl" > "$F/propagation.jsonl"
COMMIT=$(python3 -B "$D/holdout.py" commit "$F" --manifest "$MANIFEST")
printf '%s\n' "$COMMIT"
```

La commande `commit` ne prend aucun chemin de référence. L’évaluateur
vérifie ensuite le scellement, régénère les observations et compare les
entrées octet par octet avant la notation unique.

```sh
python3 -B "$D/holdout.py" score "$F" --trajectory "$T" --commit "$COMMIT" > "$F/verdict.json"
```

Le code 0 indique la réussite, le code 1 avec rapport conserve un échec.
Un contrôle technique interrompu sans rapport ne produit aucun verdict.

## Production de la référence

Reprendre le [binaire et le premier instantané](../../transient/yamal/README.md)
dans le conteneur. Chaque trajectoire a son propre dossier de notation
vide et son propre fichier de référence. La seconde commande est réservée
à l’essai du [protocole de reprise](bridge-protocol.md). Vérifier
`sha256sum -c bridge.sha256` dans le dossier du protocole avant le calcul.

```sh
exe=target/release/examples/yamal_restart
initial=/results/original/yamal-europe-snapshot-0.json
RAYON_NUM_THREADS=1 "$exe" "$initial" --holdout > /results/charge-a.json
RAYON_NUM_THREADS=1 "$exe" "$initial" --recovery > /results/charge-b.json
```

La référence TR-BDF2 utilise 121 mailles et 16 992 pas de 5 s sans rejet.
Le maximum du défaut de conservation vaut 0,6379 g sur A et
0,4878 g sur B. Les deux valeurs sont inférieures à 1 g.
Les soutirages affines par morceaux sont déclarés dans `LOAD` et
`RECOVERY`. Seule la référence en dispose. Le temps de calcul dans le
fichier de référence peut faire varier son empreinte au rejeu.

## Résultats du 20 décembre

| Méthode et trajectoire | Maximum en Pa | Maximum en kg/s | Couverture minimale | Cibles acceptées |
|---|---:|---:|---:|---:|
| [Maintien pendant la perte, charge A](holdout-report.json) | 30104,31 | 15,925637 | 84,21 % | 1/6 |
| [Correction, charge A déjà étudiée](bridge-report.json) | 943,41 | 0,313482 | 100,00 % | 6/6 |
| [Correction, charge B réservée](recovery-report.json) | 970,01 | 0,354720 | 100,00 % | 6/6 |

Sur A, le maximum initial à la section 101 survient à 74 880 s, soit au
premier paquet après la coupure de débit. Le maintien de la dernière
valeur dure 1 440 s pendant une baisse du soutirage. La correction
réestime une pente au moyen des pressions encore visibles. Cette variante
a été conçue après ouverture de A et figée avant le calcul de B.

Les trois rapports gardent les refus aux indices 25 et 49 et détectent
les 15 lectures biaisées. Chaque cible est comparée à 57 dates, dont 55
communes au maintien antérieur. Le test traite une seule perte de débit
sur une rampe localement affine. La covariance de l’état n’est pas propagée
et des intervalles larges peuvent donner une couverture élevée. Une perte
longue, un changement de pente inconnu pendant le trou ou une conduite à
débit inversé nécessitent d’autres essais. Les seuils de développement ne
confèrent aucune qualification terrain.
