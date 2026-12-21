# R08 · Une chaîne de mailles à référence analytique

## Protocole fixé avant calcul

Un seul nœud impose une pression. De l'entrée à la sortie, chaque motif
se compose d'un losange puis d'une liaison en série. Les deux chemins du
losange ont deux conduites chacun. La liaison mène à la bifurcation du
motif suivant ou à la sortie finale. Pour N motifs, les 4N + 1 nœuds et
5N conduites forment une composante ouverte avec N cycles indépendants.
Aucun nœud intérieur ne fournit ni ne prélève de gaz.

Chaque conduite horizontale mesure L = 3 600 m et comporte deux cellules.
La section vaut a A avec A = 0,25 m². Dans le chemin étroit, le chemin
large et la liaison, a vaut respectivement 1/4, 3/4 et 1. Le gaz idéal
isotherme à 256 K vérifie RT = 131 072 J/kg. Le modèle conserve l'inertie
locale, sans convection ni frottement.

Soient h le temps en heures et s la distance depuis l'entrée en unités L.
Pour la maille i, numérotée à partir de zéro, s va de 3i à 3i + 2 dans
chaque chemin puis à 3i + 3 dans la liaison. La solution exacte est

```text
p(h,s) = 3 145 728 − 2 048 h − s               Pa absolus
ρ(h,s) = p(h,s) / 131 072                       kg/m³
Q(h,s) = 5 + h/4 + s/256                        kg/s
q(h,s) = a Q(h,s) + c                           kg/s
M(h)   = 3N A L p(h,3N/2) / 131 072            kg
```

Le décalage c vaut +0,5 kg/s sur le chemin étroit, −0,5 sur le chemin
large et zéro sur chaque liaison. Cette circulation initiale persiste
sans frottement. Elle empêche de retrouver le partage des débits par
les seules sections. Aux dérivations les décalages se compensent et
les sections s'additionnent. Avec t en secondes et x en mètres,
∂q/∂t = a/(4 L) = −a A ∂p/∂x en valeurs SI et
∂q/∂x = a/(256 L) = −a A ∂ρ/∂t. Ces champs affines satisfont aussi
Euler implicite et les moyennes des cellules. La variation de masse
par heure est −3N × 3 600/256 kg. Le profil initialise le calcul.
Seuls p(h,0) et le soutirage Q(h,3N) sont prescrits ensuite.

Le [test](../../../../../back/crates/gazflow-core/tests/transient_r08_connected.rs)
emploie Euler implicite fixe à 3 600 s, tolérances relative 10⁻¹⁴ et
de continuité 10⁻¹². Essai court à 2 h sur quatre motifs, puis 24 h
sur 16, 256 et 1 049 motifs. Chaque taille utilise deux restitutions,
la dernière heure détaillée seule et toutes les heures détaillées.
Les contrôles portent sur chaque heure dans les deux modes. Refuser toute
valeur contrôlée non finie, perte de couverture, pas rejeté, réduction,
étape supplémentaire, sortie manquante ou inattendue, et tout écart
absolu supérieur aux limites du [protocole R08](protocole.md) applicables
ici. La comparaison à N copies indépendantes n'a pas de sens dans cette
géométrie.

| Contrôle | Limite |
| --- | ---: |
| Pressions nodales et aux trois points de chaque conduite | 0,001 Pa |
| Masse volumique aux points | 10⁻⁸ kg/m³ |
| Débits aux points et injections nodales | 10⁻⁹ kg/s |
| Stock global contre M(h) | 10⁻⁶ kg |
| Masse nette des frontières par heure | 10⁻⁶ kg |
| Bilan global du pas | 10⁻⁸ kg |
| Bilan global cumulé | 10⁻⁷ kg |
| Défaut maximal de continuité des cellules | 10⁻¹⁰ kg/s |

Pour chaque journée, exiger un temps écoulé et un pic résident Linux
strictement positifs, en processus neuf. Compilation optimisée, Docker
à deux CPU partagés et 6 Gio, Rayon à deux fils. Inclure construction,
validation, intégration et contrôles dans la durée. Exclure compilation
et création du processus. Aucun seuil de performance.

## Mesures du 21 décembre 2026

Les six journées du premier passage atteignent 86 400 s et respectent
les seuils à chaque heure. Chaque résolution accepte 24 pas en 24 étapes
implicites, sans rejet ni réduction. Le contrôle court sur quatre mailles
passe également dans les deux modes.

| Nœuds | Mailles | Conduites | Détail conservé | Durée (s) | Pic (Kio) | Max. pas (kg) | Max. cumul (kg) |
| ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 65 | 16 | 80 | final | 0,0225 | 6 396 | 3,877 × 10⁻¹¹ | 4,525 × 10⁻¹¹ |
| 65 | 16 | 80 | horaire | 0,0243 | 8 248 | 3,877 × 10⁻¹¹ | 4,525 × 10⁻¹¹ |
| 1 025 | 256 | 1 280 | final | 0,3808 | 19 088 | 1,866 × 10⁻⁹ | 4,757 × 10⁻⁹ |
| 1 025 | 256 | 1 280 | horaire | 0,4223 | 48 916 | 1,866 × 10⁻⁹ | 4,757 × 10⁻⁹ |
| 4 197 | 1 049 | 5 245 | final | 1,4630 | 60 604 | 4,933 × 10⁻⁹ | 1,617 × 10⁻⁸ |
| 4 197 | 1 049 | 5 245 | horaire | 1,6816 | 183 768 | 4,933 × 10⁻⁹ | 1,617 × 10⁻⁸ |

À 4 197 nœuds, le stock passe de 67 941 198,657 à 66 879 086,157 kg.
Les 1 062 112,5 kg soutirés au stock correspondent à 12,29296875 kg/s
sur 24 h. Le débit d'entrée passe de 5 à 11 kg/s, la sortie de
17,29296875 à 23,29296875 kg/s. À 24 h, la première liaison reçoit
11,0078125 kg/s et la dernière 23,2890625 kg/s. Les pressions aux deux
extrémités du réseau diffèrent de 3 147 Pa.

Sur les six calculs, les maxima absolus contre la solution analytique
restent sous 9,32 × 10⁻¹⁰ Pa, 7,11 × 10⁻¹⁵ kg/m³, 4,30 × 10⁻¹³ kg/s,
7,46 × 10⁻⁹ kg pour le stock et 1,40 × 10⁻⁹ kg pour la masse nette
horaire. Le pire défaut de continuité d'une cellule reste sous
7,11 × 10⁻¹⁵ kg/s. Pour une même taille, les deux modes donnent des
maxima et un stock final identiques en double précision.

Cette chaîne synthétique complète les [paires isolées](README.md).
Sa géométrie répétitive, sa longueur développée de 11 329,2 km sur
un chemin et ses champs affines en font un contrôle numérique. Le test
ne couvre ni les fronts de composition, ni les stations, ni les pertes
de charge par frottement. Il ne tranche aucune des contraintes de
[GasLib-4197](../c05/README.md), qui n'a pas été rejoué. Les temps
sur poste partagé ne permettent pas de comparaison de vitesse avec SIMONE.

## Reproduction

Dans le conteneur Linux du projet, depuis `/app/back`, limiter Docker
à deux CPU et 6 Gio, fixer Rayon à deux fils et les bibliothèques BLAS
et OpenMP à un fil. Laisser `R08_CONNECTED_CASE` absent de l'environnement.

```sh
cargo test --release --locked -p gazflow-core --test transient_r08_connected \
  -- --nocapture --include-ignored
```

Attendre deux tests réussis, six objets JSON préfixés par
`R08_CONNECTED` avec `pass=true` et un code de sortie nul. Les deux
modes correspondent à `hourly=false` puis `hourly=true`. Chaque processus
fils mesure sa propre mémoire résidente maximale (`VmHWM`), banc inclus.
Le lanceur poursuit les autres essais après un refus et garde les
diagnostics du processus en échec.

## Traçabilité

Le SHA-256 du protocole avant mesure (les 68 premières lignes du
présent fichier, fin de ligne incluse) vaut
`79bfda737cb4c01e12ad776875494b1c54a83cd425fa07e37dcacd1eb55acdad`.

Le premier passage a produit les six relevés ci-dessus et les deux tests
Rust ont réussi. L'image ne contenait pas le formateur Rust. La modification
du script de lancement pendant l'exécution a provoqué une erreur de
commande après les tests (code 127 du script). Une seconde exécution
utilise le formateur monté en lecture seule et reprend les mêmes seuils.

Ce rejeu réussit avec Rust 1.88.0 et Clippy sans avertissement, code de
sortie zéro. Les six stocks finaux et les huit maxima de chaque journée
sont identiques à ceux du premier passage. L'empreinte SHA-256 du
binaire de test du rejeu est
`421dd4aa64ead2aec57f80e70e348a0ac81892c8a54b7a67d370049119cd07be`.

| Nœuds | Final (s) | Final (Kio) | Horaire (s) | Horaire (Kio) |
| ---: | ---: | ---: | ---: | ---: |
| 65 | 0,0161 | 6 340 | 0,0188 | 8 336 |
| 1 025 | 0,3756 | 18 716 | 0,4586 | 48 892 |
| 4 197 | 2,2816 | 60 664 | 2,1109 | 183 612 |

À 4 197 nœuds, le classement des durées s'inverse entre les deux
passages. Ces deux observations ne permettent donc pas d'attribuer
un gain de temps au filtrage des sorties.
