# R03 · Diffusion à la fermeture et choix du maillage

**Les six essais à 160, 176 et 256 mailles passent les contrôles
hydrauliques en ligne de commande. Les six décisions physiques restent
des refus pour pression aval insuffisante.** Les seuils de la recette
sont inchangés. Cette autre série de maillages est exploratoire.

L’[essai initial](../reproduction.md) échoue sur deux contrôles différents.
Le défaut de pression à 8 s augmente après la fermeture. Le défaut de
raffinement à 6 s existe déjà avant la commande, même vanne ouverte.

## Pourquoi le premier essai échoue

Le [schéma boîte](../../../../../../back/crates/gazflow-core/src/transient/pipe.rs)
demande une durée implicite supérieure à la demi-traversée d’une maille.
Sur 64 mailles, cette limite vaut 0,03125 s. Le poids implicite
[TR-BDF2](../../../../../../back/crates/gazflow-core/src/transient/integrator.rs)
vaut 1 − 1/√2. Le pas imposé doit donc dépasser 0,106694 s.
Un pas de 0,0625 s à maillage inchangé violerait cette contrainte, même
en abaissant le minimum demandé par l’utilisateur.

À la fermeture, le [contrôleur](../../../../../../back/crates/gazflow-core/src/transient/step_control.rs)
reprend en Euler implicite et y reste pendant la détection d’un front raide.
À 64 mailles, les onze pas après 6,75 s suivent ce régime jusqu’à 8 s.
La fermeture ne peut physiquement atteindre l’aval avant 10,75 s.
La rupture de pente amont à 4 s atteint en revanche l’aval à 8 s.
La diffusion numérique du schéma de reprise affecte aussi cette rampe.

Pour isoler cet effet, le [calcul linéaire](linear.py) néglige le
frottement et déplie l’aller et le retour sur une ligne de longueur 2L.
La grandeur transportée est la baisse de pression caractéristique,
en Pa. À l’entrée, elle vaut deux fois la baisse imposée moins la
grandeur de retour avant fermeture, puis la grandeur de retour après
fermeture. La pression aval vaut la pression initiale moins la valeur
au milieu de cette ligne. Chaque étape résout le schéma boîte par
récurrence avec la condition de retour. Les dates acceptées et la
commande proviennent de la trajectoire à 64 mailles.

| Calcul | Écart à 6 s (Pa) | Écart à 8 s (Pa) |
|---|---:|---:|
| Schéma linéaire, onze pas Euler | −4,830 | −18,923 |
| Même calcul, un seul pas Euler | −4,830 | −5,386 |

Avec onze pas, l’écart maximal entre le calcul linéaire et le moteur
reste inférieur à 0,17 Pa sur toute la trajectoire. Cette expérience
explique l’ordre de grandeur du défaut à 8 s. Elle ne démontre ni
l’innocuité d’une reprise écourtée pour le front interne ni une
correction du défaut à 6 s. Le moteur conserve sa logique de reprise.

## Comparaison sur le produit

Le [lecteur](verifier.py) installe le réseau synthétique du
[pilote navigateur](../../../../../../scripts/test-r03-hydraulic.cjs)
dans un répertoire temporaire au format du catalogue local. Le nom
`GasLib-3` sert uniquement à ce chargement. L’empreinte réseau imposée
est celle de la campagne guidée. Les fichiers d’entrée du produit sont
générés à partir du [contrat R03](../contract.json). Les deux seuils,
la rampe, la borne d’étude, les trois pas, le pas minimum à la moitié
du maximum, la cadence et les options de calcul restent identiques.

Le [comparateur initial](../check.py) contrôle chaque état face aux
caractéristiques et à l’acoustique, les bilans, les crochets et les
rapports sur les dates communes. Les séries ne diffèrent que par la
longueur maximale de maille. Les simulations identiques sont rejouées
une seule fois. L’essai par lot ne réévalue pas le navigateur, le flux
ni les CSV.

| Mailles | Pas (s) | Reprises Euler après fermeture | Écart maximal avec fermeture (Pa) | Écart aux dates communes (Pa) | Rapport de ce dernier écart |
|---:|---:|---:|---:|---:|---:|
| 64 | 0,125 | 11 | 18,9064 | 4,8287 | |
| 128 | 0,0625 | 14 | 11,3169 | 3,0807 | 0,6380 |
| 256 | 0,03125 | 14 | 5,7052 | 1,9559 | 0,6349 |
| 160 | 0,125 | 4 | 11,7725 | 6,0429 | |
| 176 | 0,0625 | 9 | 9,0589 | 3,5519 | 0,5878 |
| 256 | 0,03125 | 14 | 5,7052 | 1,9559 | 0,5507 |

Les écarts sont calculés face aux caractéristiques avec frottement.
Les dates communes, tous les 0,5 s jusqu’à 6,5 s, précèdent la fermeture.
Leur maximum est aussi le maximum de toute la trajectoire vanne ouverte.
Les deux séries ferment à 6,75 s, 6,6875 s et 6,65625 s selon le pas.
Il n’y a aucune fermeture sur le second seuil. Le
[rapport](comparaison.json) conserve aussi les écarts de débit, de stock,
les bilans et la marge de pression négative de chaque essai.

**Portée du résultat.** Le choix des maillages s’appuie sur des essais
acoustiques exploratoires. Augmenter le nombre de mailles réduit ici le
nombre de reprises Euler à pas donné. Le maximum à 8 s passe sous 12,5 Pa.
Mais l’erreur aux instants communs augmente sur les deux premières grilles,
ce qui facilite la décroissance relative. La grille fine est inchangée.
Le nombre de Courant passe de 5 à 2,75 puis 2 au lieu de rester à 2.
On ne peut donc en déduire un ordre de convergence ni une amélioration
générale du schéma.

Un contrôle avec 192 mailles au lieu de 176 passe de justesse, avec
un premier rapport de pression de 0,599821 pour un plafond de 0,6.
Le refus des grilles d’origine demeure. Aucun retour de l’onde de
fermeture, réseau ramifié actif ou cycle journalier n’est qualifié ici.

## Rejeu

Employer Python 3.10 ou plus récent et le binaire du serveur avec la
[commande locale](../../../../../../back/crates/gazflow-server/src/main.rs).
Depuis la racine montée dans le conteneur de validation, après contrôle
du [budget CPU](../../../../../testing/cpu-budget.md), définir
`GAZFLOW_BIN` avec le chemin du binaire. Les entrées et sorties complètes
ne sont pas versionnées. Le lecteur crée son propre catalogue temporaire.
Il exécute douze trajectoires distinctes pour les trois séries.

```sh
set -eu
D=docs/science/validation/transient/r03-web/raffinement
out=$(mktemp)
python3 -B "$D/verifier.py" "$GAZFLOW_BIN" > "$out"
cmp "$D/comparaison.json" "$out"
python3 -B -m unittest discover -s "$D" -v
```

Le rapport comprend l’empreinte du binaire. La comparaison à l’octet
suppose le même exécutable et le même environnement numérique. Les tests
autonomes vérifient le rapport enregistré, les variantes de maillage
et le calcul acoustique simplifié.
