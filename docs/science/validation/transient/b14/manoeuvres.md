# B14 · témoins synthétiques de manœuvres rapides

Ce banc complète la recette F1 de B14. Il vérifie le moteur transitoire sur des géométries où les hypothèses, les commandes et les observables restent explicites. La fermeture indépendante de lois locales et la comparaison de maillages ont des portées distinctes.

## Contrat des essais

**Train actif.** Une alimentation à pression imposée, une station équipée d'un piston et d'un moteur à combustible, une conduite et un régulateur qui débite vers une sortie à pression fixée. Une consigne de compression varie rapidement, puis le passage de la pression calculée en entrée du régulateur sous un seuil programmé déclenche une nouvelle consigne de débit après un retard explicite. Une commande de compression relève ensuite la pression. Comparer les pressions calculées, les débits de conduite et de station, le stock, la puissance à l'arbre, le combustible, le mode de régulation et la fenêtre de déclenchement. Contrôler séparément le retard, la cohérence des commandes avant et après l'action, la conservation de masse, l'inventaire issu de l'intégrale sur les cellules et la loi de puissance idéale du piston. Comparer aux trajectoires raffinées pour la dynamique couplée, pour laquelle aucune solution fermée n'est postulée.

**Front acoustique.** Une conduite horizontale sans frottement voit sa pression amont augmenter d'une petite amplitude depuis un équilibre au repos, avec fermeture à l'aval. Deux longueurs donnent respectivement 20 et 24 cellules de même longueur, de part et d'autre du seuil de lissage prolongé du moteur. À une portée commune, comparer à la solution caractéristique linéarisée avant la première réflexion aval. Pour `χ = RT`, la perturbation linéaire vérifie `∂t p′ + (χ/A) ∂x q′ = 0` et `∂t q′ + A ∂x p′ = 0`. L'onde incidente a la célérité `√χ` et la relation `q′ = A p′/√χ`. La comparaison commence au saut de 10 kPa à 1,25 s, à la sonde située à 500 m, et se termine avant le retour de la première réflexion de la conduite courte. Le délai à mi-hauteur, la largeur entre 10 et 90 % et les excursions hors de l'intervalle de pression idéal sont mesurés séparément sur les pas acceptés. La localisation interpolée vaut entre deux observations et ne constitue pas un encadrement du front continu.

**Régulateur C1 en rampe.** Reprendre C1 et son calendrier C5, le modèle, les tolérances, et les mailles documentées. Constater le premier arrêt le cas échéant, les rejets et la couverture. Contrôler les deux équilibres attendus avec la formule indépendante en pression au carré dans le domaine calculé. Aucun assouplissement des réglages.

Pour le train actif, varier le pas à maillage fixe, puis le maillage à pas fixe, au-dessus du plancher inverse de Courant du schéma boîte. Publier les plafonds demandés et les pas réellement acceptés. Une réduction imposée par une rupture ou une recherche de seuil se distingue d'un refus numérique. Une comparaison en temps utilise des fenêtres communes et exclut les interpolations qui traversent un saut de commande. Pour chaque seuil, séparer l'heure de constat, les bornes, la commande retardée et les intervalles non résolus. Une absence de témoin n'établit pas le respect de la limite en temps continu.

Le stock est comparé à `A∫p dx / χ` sur les profils de pression acceptés. Ce contrôle vérifie la cohérence de l'inventaire avec le champ exporté. Il conserve le même champ numérique pour la densité et ne constitue pas un second calcul de pression. Le bilan signé utilise en plus l'intégrale des flux des étages publiée par le moteur. Sans pertes ni recyclage dans la station synthétique, la puissance de l'arbre est recalculée par `q_livré Cp T [(p_sortie/p_asp)^(R/Cp) − 1] / η`, puis le débit combustible par `(100000 W + 2,5 P_arbre) / PCI`. L'identité `q_asp − q_livré = q_comb` est contrôlée séparément.

## Reproduction

Depuis la racine du dépôt, avec l'image de développement montée comme dans Compose. Aucun téléchargement de corpus ne sert à ces trois témoins. Le fichier JSONL conserve les états acceptés même si une intégration s'arrête. La vérification Python utilise la bibliothèque standard.

```sh
out="$(mktemp -d)"
docker compose run --rm --no-deps -T back cargo run --locked --offline \
  -p gazflow-core --no-default-features --example b14_active_maneuvers > "$out/observations.jsonl"
python3 docs/science/validation/transient/b14/check_manoeuvres.py \
  "$out/observations.jsonl" > "$out/mesures.json"
```

On peut ajouter `-- acoustic`, `-- c1` ou `-- active_dx125` à la commande Rust pour isoler un ensemble. Le contrôle Python demande le jeu complet.

## Résultats après correction de la découpe des pas

Le [calage du dernier intervalle](calage-pas.md) permet aux sept configurations actives d’atteindre 180 s et aux deux fronts d’atteindre 6,25 s. La commande retardée est constatée dans les sept calculs, avec 28 kg/s après application. Le contrôle par défaut refuse toute couverture tronquée sur ces neuf cas. L’option `--historical-prefixes` permet de mesurer les anciens préfixes à titre de diagnostic.

Les écarts maximaux ci-dessous dépendent du calendrier décrit plus bas. La différence de date d’application est donnée en valeur absolue. La comparaison avec la grille la plus fine change à la fois le pas et la maille.

| Comparaison par maille et plafond | Sondages | Pression (Pa) | Débit livré (kg/s) | Stock (kg) | Arbre (kW) | Combustible (kg/s) | Date (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 125 m, 4 et 2 s | 578 | 1 474 | 1,253 | 6,041 | 81,12 | 0,004056 | 0 |
| 125 m, 2 et 1 s | 595 | 1 192 | 1,126 | 4,260 | 72,90 | 0,003645 | 0 |
| 400 et 250 m, 4 s | 571 | 1 948 | 0,826 | 10,265 | 53,46 | 0,002673 | 0,441 |
| 250 et 125 m, 4 s | 565 | 1 101 | 1,886 | 12,774 | 122,11 | 0,006106 | 0,102 |
| 500 et 400 m, 4 s | 569 | 6 082 | 4,094 | 14,774 | 265,03 | 0,013252 | 0,645 |
| 125 m, 1 s et 62,5 m, 0,5 s | 600 | 2 037 | 1,089 | 10,540 | 70,49 | 0,003524 | 0,326 |

Les maxima sur un préfixe peuvent fortement sous-estimer ceux de la manœuvre complète. À 125 m entre 2 et 1 s, l’écart de pression passe d’environ 49 Pa à 1 192 Pa en incluant les instants suivant la commande. Les écarts spatiaux de débit et de puissance ne décroissent pas systématiquement. Seule la grille à 62,5 m résout le franchissement à 0,4 s près. Les six autres intervalles restent signalés. Les [mesures de régularité](regularite.md) donnent les nouveaux résultats acoustiques et les cinq essais C1 adaptatifs.

## Résultats historiques avant correction

Mesures ci-dessous obtenues sur `1cef8cf`. Dans le train actif, la consigne passe de 5,57 à 5,44 MPa absolus entre 24 et 104 s, puis à 5,56 MPa à 120 s. Le régulateur maintient d'abord 50 kg/s. Un passage sous 5,18 MPa ramène sa consigne à 28 kg/s après un retard de 13 s. Le seuil de réarmement est 5,50 MPa et la tolérance de localisation vaut 0,4 s.

| Maille et plafond de pas | Dernier état accepté (s) | Constat (s) | Largeur du crochet (s) | Application observée |
| --- | ---: | ---: | ---: | --- |
| 500 m, 4 s | 175,847099 | 100,407735 | 2,203868 | Oui |
| 400 m, 4 s | 180 | 99,763094 | 1,763094 | Oui |
| 250 m, 4 s | 180 | 100,203868 | 1,101934 | Oui |
| 125 m, 4 s | 180 | 100,101934 | 0,550967 | Oui |
| 125 m, 2 s | 180 | 100,101934 | 0,550967 | Oui |
| 125 m, 1 s | 112 | 100,101934 | 0,550967 | Absente du préfixe |
| 62,5 m, 0,5 s | 179,466937 | 99,775483 | 0,275483 | Oui |

Les six crochets de plus de 0,4 s ont un intervalle `time_tolerance`. La maille de 62,5 m réduit le crochet à 0,275483 s. À 125 m et 1 s, l'action prévue à 113,101934 s figure au journal de l'événement. Elle est hors de la couverture, qui s'arrête à 112 s. À 500 m et à 62,5 m, le contrôleur s'arrête tardivement avant 180 s. Le journal de suivi et les états antérieurs restent disponibles.

Les comparaisons utilisent un calendrier de sondage de 0,25 s et les seules fenêtres communes. Les interpolations qui traversent la manœuvre programmée, la manœuvre conditionnelle ou l'intervalle entre deux heures de manœuvre différentes sont exclues. Les amplitudes ci-dessous sont des écarts maximaux entre calculs, sans estimation d'ordre de convergence. À 125 m et 1 s, la comparaison s'arrête avant la commande retardée. Les 50 puis 28 kg/s à la sortie sont prescrits sur ce cas. Le débit comparé au tableau est celui livré par la station, mesuré au port d’entrée de la conduite.

| Comparaison par maille et plafond | Sondages | Pression (Pa) | Débit livré (kg/s) | Stock (kg) | Arbre (kW) | Combustible (kg/s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 125 m, 4 et 2 s | 578 | 1 474 | 1,253 | 6,041 | 81,12 | 0,004056 |
| 125 m, 2 et 1 s | 352 | 49,01 | 0,044 | 0,354 | 2,88 | 0,000144 |
| 400 et 250 m, 4 s | 573 | 2 027 | 1,810 | 15,231 | 117,17 | 0,005858 |
| 250 et 125 m, 4 s | 565 | 1 101 | 1,886 | 12,774 | 122,11 | 0,006106 |
| 500 et 400 m, 4 s | 573 | 5 031 | 3,401 | 15,734 | 220,20 | 0,011010 |
| 125 m, 1 s et 62,5 m, 0,5 s | 353 | 25,55 | 0,012 | 0,098 | 0,81 | 0,000041 |

Entre 400 et 125 m à pas fixé, l'écart de pression décroît dans les comparaisons successives alors que l'écart maximal de puissance augmente légèrement. De 500 à 400 m, le nombre de cellules passe de 20 à 25 et le seuil du lissage de front est franchi. Le témoin acoustique isole ce changement à longueur de maille fixée. Sur le train actif, la différence de combustible par rapport à la loi indépendante est au plus `1,17 × 10⁻¹⁰ kg/s` et le résidu de masse des étages au plus `1,01 × 10⁻¹⁰ kg`. La quadrature indépendante du flux net aux instants acceptés, de 24 s à la dernière observation avant l'action, donne des écarts de stock absolus de 0,347, 0,060 et 0,014 kg pour les pas de 4, 2 et 1 s à 125 m. Ce calcul de post-traitement a une quadrature différente de celle des étages.

### Front acoustique et C1

La mesure du front repose sur le préfixe jusqu'à 5,5 s, avant le retour de la première réflexion à 6,414 s sur la conduite de 20 cellules. Les deux calculs s'interrompent après la fenêtre d'analyse et avant l'horizon demandé de 6,25 s. La variation de débit théorique est de 5,070 kg/s pour l'échelon linéarisé de 10 kPa. Les résultats pour le débit ont les mêmes retards et étalements aux chiffres affichés.

| Longueur, maille de 62,5 m | Dernier état (s) | Pas Euler de reprise | Retard à 50 % (s) | Largeur 10–90 % (s) | Dépassement de pression | Précurseur de pression |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 250 m, 20 cellules | 5,744233 | 1 | 0,048 | 0,502 | 10,26 % | 8,55 % |
| 1 500 m, 24 cellules | 5,781250 | 5 | 0,094 | 1,336 | 0,46 % | 30,59 % |

Le précurseur est le maximum de la perturbation aux instants observés avant l'arrivée analytique. Le lissage supplémentaire réduit le dépassement sur ce cas, avec un front plus large et avancé à faible amplitude. L'arrivée à mi-hauteur est retardée dans les deux cas. Le témoin utilise une onde de faible amplitude et ne qualifie pas les manœuvres industrielles.

C1 adaptatif conserve l'erreur relative par défaut de `10⁻⁴`, le rapport maximal de 2 et le plafond de 60 s. À 500 m, le premier essai s'arrête à 0 s, erreur normalisée 1,455231 au plus petit pas admissible de 0,645497870 s. À 250 m, le préfixe atteint 3 600 s, puis l'erreur normalisée vaut 1,165565 au plus petit pas admissible de 0,322748935 s. À pas imposé à 500 m, les deux paliers à 7 200 et 14 400 s satisfont la pression à 1 Pa et les critères de débit historiques. La couverture tronquée en adaptatif ne permet pas de confirmer le retour au régime initial.
