# GazFlow et les courbes de SIMONE sur le triangle

Sur [les entrées du triangle](reference-input.json), les deux pressions
s’écartent au maximum de 0,0583 bar des points lus dans l’article.
Le débit de la source diffère d’au plus 0,787 Sm³/s. Le stock calculé par
GazFlow est inférieur à chaque date. L’écart atteint 1,13 % de la lecture
SIMONE. La comparaison porte sur des tracés publiés, sans accès à une
installation du logiciel. La qualification V4 reste partielle.

Le [chronométrage de GazFlow](../../benchmarks/d14-full-networks/bilan-20-decembre.md)
porte sur le seul cas principal. La médiane de 30,287 ms inclut le lancement,
le calcul initial et l’export. Aucune durée comparable de SIMONE n’est établie.

## Mesures

Le [protocole initial](protocol.md) retient Papay et Colebrook-White sur
une maille par conduite et des pas de 180 s. Les 49 instants incluent
le départ stationnaire. Les quatre débits sont orientés suivant la
[fiche des données](README.md). Les maxima sont absolus. Le biais est la
moyenne de GazFlow moins la lecture de SIMONE.

<!-- chiffres:triangle -->
| Mesure | Erreur absolue moyenne | Maximum | Biais | Dans la précision de lecture |
|---|---:|---:|---:|---:|
| Pression 2 en bar | 0,03121 | 0,05605 | −0,01034 | 5/49 |
| Pression 3 en bar | 0,03161 | 0,05826 | −0,01203 | 4/49 |
| Entrée en Sm³/s | 0,21357 | 0,78668 | +0,02606 | 42/49 |
| Conduite 1 en Sm³/s | 0,36787 | 0,55105 | +0,03553 | 13/49 |
| Conduite 2 en Sm³/s | 0,38396 | 0,56632 | +0,00911 | 12/49 |
| Conduite 3 en Sm³/s | 0,03191 | 0,08374 | −0,00798 | 49/49 |
| Stock en millions de Sm³ | 0,04382 | 0,04648 | −0,04382 | 0/49 |
<!-- fin:triangle -->

Le [rapport de départ](comparison.json) inclut les dix configurations.
Avec 20 tronçons par conduite à 180 s, les maxima sont de 0,0452 bar,
0,366 Sm³/s à l’entrée et 1,09 % de stock. Le passage à 90 s les change
peu. À 180 s et une maille, un Darcy constant de 0,012 porte l’écart de
pression à 0,445 bar. La sensibilité au frottement dépasse celle au pas.

L’écart de stock à l’instant initial vaut environ −43 860 Sm³. Le plus
grand écart des variations de stock depuis cet instant est d’environ
3 300 Sm³. Le [second rapport](sutton.json) reprend les dix essais en
changeant uniquement les paramètres pseudo-critiques. Sur la grille
principale, l’écart maximal de stock tombe à 0,24 % et le biais change
de signe. On ne peut donc pas attribuer l’écart au seul schéma temporel.
Les vingt configurations ont été exécutées deux fois sur le moteur de
`c13a0a3` avec des sorties identiques. Les dix sorties de la série principale
ont aussi été reproduites à l’octet près sur `fe2a512`. Le défaut de masse maximal reste
inférieur à 0,002 g. Il mesure la conservation interne, indépendamment
de l’exactitude du stock initial.

## Méthode de lecture et analyse de sensibilité

[Pambour, Bolado-Lavin et Dijkema, §4.1 et figures 6 à 8](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=14),
DOI 10.1016/j.jngse.2015.11.036. Le PDF de l’Université de Groningue
n’est pas redistribué. Le serveur recrée la couverture et l’empreinte du
PDF peut changer. Relever les fichiers obtenus au moment du rejeu.

Page 684 du journal, les pressions SIMONE sont orange à trait mixte sur
les deux panneaux du haut. Le stock est le trait noir mixte du panneau
inférieur droit. On retient les extrémités des segments vectoriels, sans
interpolation ni recalage. Les 49 instants vont de zéro à 24 h par pas de
30 min. Chaque échelle est vérifiée sur sept graduations. Les débits des
pages 684 et 685 sont relus sur les quatre tracés mixtes et contrôlés sur
les treize dates déjà numérisées dans le dépôt, pour les deux auteurs de
courbes. Les valeurs sont arrondies à 0,01 bar, 0,1 Sm³/s et 0,001 million
de Sm³. Les marges de lecture des pressions et débits reprennent la fiche.
Pour le stock, 0,3 million de Sm³ occupent environ 372 pixels à 180 dpi.
On retient 0,002 million de Sm³, un peu plus de deux pixels. Ces marges
quantifient seulement la lecture du graphique. Les comptes de points
dans ces marges ne sont pas un score de qualification.

La variante de sensibilité a été décidée après observation du biais de
stock. Elle conserve tous les pas, les maillages et les deux frottements.
Seules les deux constantes pseudo-critiques changent, sans ajustement
numérique à SIMONE. [Corrélation de Sutton, formules A-5 et A-6](https://blasingame.engr.tamu.edu/z_zCourse_Archive/P324_reference/P324_Course_Notes_%28pdf%29/P324_02A_Mod1_02_FluidProp.pdf#page=22).
À densité relative 0,6, elle donne 676,904 psia et 352,26 °R, soit
environ 4,667 MPa et 195,70 K. Elle illustre la dépendance au modèle de
gaz. Elle ne permet pas de retrouver la composition ou les réglages
réellement utilisés par SIMONE.

## Reproduction

Le [programme Rust](../../../../../back/crates/gazflow-core/examples/simone_triangle.rs)
ne reçoit que la fiche des entrées. Depuis la racine du dépôt, garder le
PDF hors du dépôt. Utiliser Python 3.12 et PyMuPDF 2.1. Le profil de
sensibilité est engendré séparément sans réécrire le fichier source.
Définir `PDF` avec le chemin du document universitaire et appliquer au
conteneur le quota partagé de la [procédure D14](../../benchmarks/d14-full-networks/README.md).

```bash
set -eu
D=docs/science/validation/transient/osiadacz_triangle
out=$(mktemp -d)
src=back/crates/gazflow-core/examples/simone_triangle.rs
python3 -B -m unittest discover -s "$D" -p test_compare_triangle.py
python3 -B "$D/sensitivity.py" "$src" > "$out/sutton.rs"
for arm in simone_triangle sutton
do
  mount=()
  if test "$arm" = sutton; then
    mount=(-v "$out/sutton.rs:/app/$src:ro")
  fi
  docker compose run --rm --no-deps -T -e RAYON_NUM_THREADS=1 -e CARGO_BUILD_JOBS=2     "${mount[@]}" back bash -ec '
      cargo test --locked --release -p gazflow-core --example simone_triangle >&2
      cargo build --locked --release -p gazflow-core --example simone_triangle >&2
      target/release/examples/simone_triangle "$1"' replay "/app/$D/reference-input.json" > "$out/$arm.jsonl"
  python3 -B "$D/compare_triangle.py" "$D" "$PDF" "$out/$arm.jsonl" > "$out/$arm.json"
done
```

Le PDF peut changer d’empreinte au téléchargement. Le lecteur exige
l’identification des sept séries et la concordance des débits avec les
lectures déjà publiées dans le dépôt. Aucun graphique externe n’est
redistribué. Le temps d’exécution de SIMONE n’est pas publié pour ce cas.
