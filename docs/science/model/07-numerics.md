# Résolution numérique stationnaire

## État et assemblage

Le modèle L4 couvre un gaz homogène isotherme, des conduites, des résistances, des
conduites courtes et des vannes à état donné. La température, la loi de frottement
et le mode d'évaluation de l'EOS sont fixés pour toute la résolution. Un appel
initial exige une pression prescrite par composante passante. Le débit aux nœuds
à pression prescrite se déduit du bilan. Aux autres nœuds, l'injection prescrite
est positive vers le réseau et nulle par défaut. Les pressions sont absolues.

Les nœuds reliés par des organes sans perte partagent une inconnue de pression.
Les autres inconnues sont la pression intérieure des conduites maillées et un
débit massique par maille ou résistance. Une conduite utilise une maille par
défaut. Une longueur maximale découpe chaque conduite en mailles de même
longueur et du même différentiel d'altitude. Après résolution, les équations de
bilan reconstituent les débits des organes contractés dans un arbre couvrant.
La circulation indéterminée portée par chaque corde sans perte est fixée à zéro
et signalée.

La référence de pression est la plus grande pression prescrite. La référence
de débit est le plus grand module d'injection parmi les groupes contractés,
avec un plancher de 1 kg/s. Les pressions et débits sont divisés par ces
références. Les lignes hydrauliques des conduites sont divisées par le carré
de la pression de référence. Les lignes de résistance sont divisées par la
pression de référence et les bilans par le débit de référence.

La structure utilise un appariement équations-inconnues avant la
factorisation. La Jacobienne est stockée en colonnes comprimées. Les
dérivées hydrauliques utilisent trois voies duales locales, pression d'origine,
pression de destination et débit. Les bilans linéaires utilisent leurs
coefficients d'incidence exacts. La requête choisit un assemblage séquentiel
par défaut ou parallèle. L'évaluation parallèle des mailles écrit dans
des emplacements individuels, puis les contributions sont sommées dans le même
ordre pour tous les nombres de fils. L'analyse symbolique COLAMD de la LU
creuse est réutilisée par l'initialiseur, Newton et la continuation. Une
nouvelle résolution reconstruit actuellement la structure et son analyse.

Le terme temporel de l'assemblage est stationnaire en L4. L'interface réserve
l'état précédent et le pas pour le futur assemblage physique implicite.
[Assemblage](../../../back/crates/gazflow-core/src/assembly/system.rs)
[Conduites et frottement](02-pipe.md)

## Initialisation, Newton et continuation

L'initialisation froide linéarise les équations de perte autour de la pression
de référence avec une variable de pression au carré. La résistance au débit
est issue d'une sécante symétrique aux débits de référence opposés, avec une
pente minimale adimensionnelle de `1e-8`. Elle reste définie pour une loi
strictement quadratique ou une perte fixe. Pour une perte fixe, la sécante
est centrée à l'origine afin que l'initialiseur à débit nul et pressions égales
n'impose aucun signe arbitraire. Newton évalue ensuite la loi exacte de
la chute signée. Une estimation négative de
pression au carré ramène la variable à la pression de référence. Les
pressions et débits d'une étude voisine peuvent être fournis par identifiant.
Les données manquantes reprennent l'état froid et les pressions prescrites
restent prioritaires. Une tentative chaude en échec déclenche une reprise
froide dans le budget d'itérations disponible.

Newton cherche un pas pour diminuer `½‖F‖²₂` sur les équations mises à l'échelle.
La recherche d'Armijo emploie le coefficient `1e-4` et divise le pas par deux
jusqu'à 32 fois. Un pas décroissant en pression garde 1 % de marge avant le
plancher. Celui-ci vaut le dixième du minimum entre 10 Pa et la plus petite
pression prescrite. Les évaluations qui sortent du domaine du gaz sont
rejetées par la recherche linéaire.

Newton utilise le budget d'itérations de la requête. Une recherche linéaire
en échec ou trois pas consécutifs qui réduisent le carré de la norme du résidu
de moins de 0,1 % déclenchent la continuation si le budget le permet.

La continuation ajoute aux bilans des nœuds libres un stockage fictif
`(p* − p*ancien) / Δτ`, avec pression normalisée `p*` et pas numérique
`Δτ`. Le pas initial vaut 1. Un succès qui réduit le résidu stationnaire
multiplie le pas par quatre et déclenche un nouvel essai sans stockage. Un
rejet restaure l'état précédent et divise le pas par quatre. Huit rejets
consécutifs ou l'épuisement du budget global terminent la continuation.
Seules les équations sans stockage fictif certifient l'état publié.
[Newton](../../../back/crates/gazflow-core/src/steady/newton.rs)
[Continuation pseudo-transitoire](../../../back/crates/gazflow-core/src/steady/ptc.rs)

## Critères et diagnostics

L'estampille contient les tolérances, le modèle et le régime EOS. La fiche de
fermeture du résultat enregistre la composition, la température, le frottement
effectif, la viscosité prescrite le cas échéant, le réglage de maillage, le
seuil d'avertissement de vitesse, le mode d'assemblage et les paramètres de
la table utilisée.

- Le maximum des résidus hydrauliques mis à l'échelle respecte `1e-8` par défaut.
- Le bilan d'un nœud libre est rapporté à la somme du module de son injection
  et des modules des débits qui lui sont incidents, avec un plancher à
  `1e-3` de la référence de débit. Son maximum respecte `1e-12` par défaut.
- La norme maximale du pas, rapportée à la plus grande valeur entre 1 et le
  module de la variable normalisée, respecte `1e-8` par défaut.

`IllPosed` identifie les données ou objets incompatibles, les composantes
initialement sans pression et les défauts de rang structurel.
`NotConverged` joint la raison, le nombre d'itérations et le nom de la pire
équation évaluée. Seule une solution vérifiée expose les pressions et les
débits. Le résultat inclut le débit volumique de référence et les indicateurs
de vitesse, Reynolds, Darcy et Mach par maille.

Après un changement explicite de la topologie, une zone nouvellement isolée et
sans injection peut conserver la dernière pression à l'un de ses nœuds.
L'appel de continuation enregistre les ancrages et signale les zones
concernées. Le solveur initial et le démarrage chaud ordinaire gardent la
vérification stricte des pressions prescrites. En L4 les vannes gardent leur
état donné au cours d'une résolution. La future sélection d'état des organes
actifs pourra déclencher cette même continuation.

Les tests comparent la Jacobienne complète aux différences finies, vérifient
la positivité du pas, le résidu après continuation, la reproductibilité
parallèle, l'invariance d'orientation et le bilan de 1 000 petits réseaux
maillés. [Tests stationnaires](../../../back/crates/gazflow-core/tests/steady_l4.rs)

## Bancs GasLib

Le banc `steady_gaslib` charge les topologies avant la mesure et chronomètre la
résolution complète, y compris la préparation structurelle, l'analyse symbolique
et la production des diagnostics. Il compare un calcul à froid et un calcul
voisin avec les débits de sortie augmentés de 1 % et l'état froid en
initialisation. La température vaut 288,15 K. Le gaz est du méthane pur évalué
par GERG direct ou par une table en pression construite hors mesure, de 1 à
250 bar absolus avec 121 nœuds. Le frottement est Colebrook-White dans les deux
régimes. Le banc de performance utilise ainsi ses propres fermetures pour
GasLib-135, dont il reprend la topologie réduite et les conditions du cas V4.

Pour GasLib-582 et GasLib-4197, les fichiers de réseau et de stations sont
chargés puis seuls les organes passifs sont conservés. Une pression de 60 bar
absolus est imposée par composante, à la première entrée par identifiant ou au
premier nœud si la composante est sans entrée. Chaque sortie non ancrée
prélève 0,02 kg/s. Ces conditions synthétiques rendent la taille et la
géométrie reproductibles. Les trois bancs sélectionnent explicitement
l'assemblage parallèle avec quatre fils Rayon sur un Intel Core Ultra 7 155H
(x86-64), sous Rust 1.88 dans Docker.

```sh
RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- \
  --noplot --warm-up-time 0.1 --measurement-time 0.5 --sample-size 10
```

[Cas GasLib-135 réduit](../validation/cases/v4_pandapipes_gaslib135/README.md)
[Procédure et cas du banc](../../../back/crates/gazflow-io/benches/steady_gaslib.rs)
