# La réflexion idéale décrit-elle les pressions mesurées ?

**Après le retour théorique au capteur, le modèle idéal surestime la
baisse de pression jusqu’à 15,43 bar.** À PT215, à 49,970 m de l’ouverture,
le dernier échantillon à 310,60 ms donne une baisse de 35,56 bar dans le
calcul et de 20,13 bar au laboratoire. Cette erreur dépasse l’effet du
décalage de l’horloge testé ici.

[Protocole avant extraction](protocole.md) · [Observations dérivées](mesures.json) · [Résultats de la CLI](resultats.json) · [Équations du tube](../README.md)

## Essai et comparaison

Le [classeur SINTEF, essai 11](https://zenodo.org/records/3928227) provient de
S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang et
S. W. Løvseth (2020), DOI 10.5281/zenodo.3928227,
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Les auteurs
attribuent à la réflexion sur le fond fermé un changement de pente vers
0,18 s dans les [courbes de pression, § 4.1, figure 7](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12).
Cette indication ne donne pas une date de passage indépendante pour chacun
des capteurs.

Le [lecteur](extraire.py) réutilise le [contrôle de provenance](../../azote/README.md).
Il lit 36 355 dates communes aux 16 pressions entre −51,830 et +311,705 ms.
Pour chaque voie, il soustrait la médiane locale à ±100 µs de la médiane
de départ entre −45 et −5 ms. Cette baisse ne dépend pas d’un décalage
constant du zéro du capteur. Aucun recalage temporel individuel n’est effectué.

Le [comparateur](comparer.py) interroge `gazflow-back tube -` en deux lots.
L’ouverture est au milieu de deux moitiés de 61,654 m. La moitié droite
représente le tube expérimental. Les pressions des deux moitiés sont
indépendantes et le débit à chaque lèvre est sonique dans le modèle.
L’expérience ne mesure pas le rejet simultané des deux côtés.

Chaque voie fournit 51 baisses, de 181,18 à 310,60 ms environ. On
répartit les 816 couples voie et date selon l’arrivée calculée de l’écho.
Un second calcul prolonge volontairement l’éventail initial au-delà de
sa validité physique, pour isoler l’effet de la réflexion dans le modèle.

| Couples comparés | Nombre | Erreur absolue moyenne avec fond (bar) | Sans retour (bar) |
|---|---:|---:|---:|
| Avant l’écho local | 627 | 4,696 | 4,696 |
| À partir de l’écho local | 189 | 10,129 | 5,587 |
| Ensemble | 816 | 5,955 | 4,902 |

Sur les 189 couples après retour, 19 écarts absolus diminuent et 170
augmentent quand on tient compte du fond. Décaler l’observation de −1 ms
ou +1 ms donne respectivement 10,199 et 10,063 bar avec le fond.
L’accord apparent du prolongement simple ne justifie pas de supprimer
la réflexion. Les erreurs sont déjà importantes avant son arrivée.
Les capteurs proches du fond contribuent davantage aux 189 couples.
Ces résultats portent sur **un essai**, à réservoir de gaz, paroi,
instrumentation et ouverture communs.

## Relecture dans GazFlow

Dans [le volet du tube](../../../../../../quickstart.md#suivre-une-onde-de-détente-en-tube-isolé),
charger les capteurs SINTEF. Les quatre voies PT201, PT212, PT215 et PT216
illustrent les abords de l’ouverture, une distance intermédiaire et le fond.
Leur abscisse globale est 61,654 m plus la distance à la coupure.
Les observations restent masquées si les entrées ou l’ordre des capteurs
changent. Le rapport du navigateur joint les baisses et leur provenance
au calcul. La CLI renvoie seulement les grandeurs calculées.

La série `steel_drops_bar` vient du [banc de paroi en azote réel](../paroi/README.md).
Le navigateur l’affiche uniquement pour les mêmes quatre capteurs et les
mêmes instants que les mesures. Sa lecture ne lance aucun calcul Euler.

## Influence du nombre de points par capteur

![Erreur absolue moyenne par capteur et nombre de points après réflexion](../capteurs.svg)

L’essai compte 51 points à PT216 contre un seul à PT201 après le
retour théorique. Le [graphique](../figure.py) reprend les erreurs
absolues moyennes de chaque capteur, arrondies au millionième de bar
dans les rapports, puis donne le même poids à chaque capteur.
L’écart moyen tombe de 6,33 bar pour le modèle idéal à 1,59 bar pour
le modèle avec frottement, puis 0,33 bar avec l’acier. Ce calcul de
sensibilité utilise les mêmes données et conserve les mêmes dates.

La moyenne avec acier reste inférieure à celle du calcul idéal pour
15 capteurs sur 16. À PT206, avec deux points, le calcul idéal est
plus proche. Le passage du frottement seul à l’acier aggrave les
écarts à PT201 et PT202, chacun représenté par un seul point.
Ces observations successives sur le même essai sont corrélées.

## Ouvrir le rapport hors ligne

Depuis la racine du dépôt, après avoir construit l’image du moteur,
produire un fichier HTML autonome avec la [commande de rapport](rapport.py).

```bash
docker compose run --rm --no-deps -T back sh -ec '
  cargo build --quiet --locked -p gazflow-server --bin gazflow-back
  python3 -B ../docs/science/validation/transient/e06/tube49/mesures/rapport.py target/debug/gazflow-back
' > azote.html
```

Ouvrir `azote.html` dans le navigateur. Sélectionner un capteur puis
déplacer le curseur. Le fond grisé repère le retour du modèle idéal.
Le fichier contient les 16 séries mesurées, le calcul idéal refait par la
CLI et les résultats enregistrés du modèle avec acier. Les données restent
sur le poste. L’export CSV donne les baisses en bar avec virgule décimale
et séparateur point-virgule. La dernière colonne vaut 1 dès le retour
théorique idéal. Le script recalcule les erreurs de chaque capteur et
les compare aux rapports avant de produire le document.

## Reproduire les résultats

Depuis la racine du dépôt, après avoir construit l’image du moteur.
La comparaison et la vérification des valeurs de l’interface utilisent
les observations dérivées déjà fournies.

```bash
docker compose run --rm --no-deps -T -v "$PWD/front/src/fixtures/nitrogen11.json:/tmp/observations.json:ro" back sh -ec '
  cargo build --locked -p gazflow-server --bin gazflow-back
  p=../docs/science/validation/transient/e06/tube49/mesures
  python3 -B "$p/comparer.py" target/debug/gazflow-back --check
  python3 -B "$p/interface.py" /tmp/observations.json
  python3 -B "$p/../figure.py" --check
'
```

Pour refaire seulement l’extraction du classeur, définir `AZOTE_XLSX`
sur le [fichier original](https://zenodo.org/records/3928227/files/Exp11_N2_51.3bar_10.0C.xlsx?download=1).
Python 3.10 ou plus récent et sa bibliothèque standard suffisent.

```bash
p=docs/science/validation/transient/e06/tube49/mesures
out=$(mktemp -d)
python3 -B "$p/extraire.py" "$AZOTE_XLSX" > "$out/mesures.json"
cmp "$p/mesures.json" "$out/mesures.json"
```
