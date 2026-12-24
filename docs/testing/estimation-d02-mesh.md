# D02 · Recette R12 sur une maille de transport synthétique

La [recette à plusieurs boucles](estimation-d02-multiloop.md) étend ce cas à des conduites partagées. Le [calcul dynamique indépendant](../science/validation/series/d02-dynamic/README.md) examine les variations de stock.

Le [protocole figé](estimation-d02-mesh-protocol.json) précède l’implémentation et l’essai. Le test vérifie son SHA-256 `387e562ebb82595f86edba9cf10f29ba92f31e149fdd4595af40d917cd74b71d`. Cette recette complète la [conduite unique](estimation-d02.md) sans modifier ses critères. [Hypothèses et calcul](../science/model/estimation-d02-mesh.md).

## Vérité analytique indépendante

Le gaz entre en A, rejoint D par A-B-D et A-C-D, puis E par D-E. Les longueurs des deux chemins parallèles valent 40 km et 90 km, la branche terminale mesure 22 km. Le second chemin est déclaré en sens opposé. Deux soutirages distincts en D et E varient toutes les cinq minutes sur trois journées identiques de 288 instants.

Les pertes équivalentes des deux chemins parallèles ont des coefficients 400 et 900 millions de Pa²/(kg/s)². L’égalité des pertes et la somme des débits imposent les fractions 0,6 et 0,4. Le coefficient équivalent vaut donc 144 millions. La vérité d’essai utilise directement ces fractions et cette réduction analytique, indépendamment de la résolution par arbre et fermeture de maille. Pour `i = 0`, A est à 6 MPa absolus, les retraits valent 2 et 8 kg/s, les branches transportent 6 et 4 kg/s. Les pressions absolues attendues en D et E valent respectivement 5 998 799,879976 et 5 997 626,197088 Pa. Les pressions de D et E et les débits des cinq conduites ne figurent jamais dans l’archive d’entrée.

## Rejeu et témoins

L’archive contient trois pressions A, B et C et deux injections externes D et E. Les pressions sont perturbées par un motif déterministe de ±20 Pa. C subit un biais de +900 Pa dès l’indice 432. Les écarts-types déclarés sont 30 Pa et 0,005 kg/s. Les injections sont exactes quand elles sont disponibles. La pression B est absente à 285, C est hors service à 470, et toutes les pressions manquent de 310 à 313. L’injection E manque à 600, celle de D est mauvaise à 601.

Le rejeu compare l’instantané robuste à une fenêtre rétrospective de 20 min, instant courant inclus, avec âge maximal de 10 min et échelle d’incertitude supplémentaire de 20 Pa/min. Une demi-largeur dépassant 1 000 Pa déclenche un diagnostic. Le maintien du dernier résultat instantané disponible sert de témoin sur les seuls instants communs, hors première date sans antécédent. Le second témoin vérifie séparément que la persistance à 24 h des pressions véritables est exacte sur les deux dernières journées sans bruit, soit 1 152 valeurs en D et E. Cette vérité passée reste inaccessible aux estimateurs.

Les critères figés sont une erreur maximale inférieure à 250 Pa en instantané et à 350 Pa en fenêtre, une erreur moyenne absolue commune strictement inférieure au maintien, une couverture descriptive d’au moins 90 % et les dates exactes de refus du protocole. Les tolérances de bilan sont 10⁻¹⁰ kg/s et 0,1 Pa². Le cas sans perturbation contrôle en outre les cinq pressions à 10⁻⁵ Pa et les cinq débits à 10⁻¹⁰ kg/s près, dans les deux ordres de déclaration des conduites.

## Contre-épreuves et reproduction

Le retrait de C-A conserve un arbre permettant la reconstruction. Le retrait de D-E isole E et interdit de publier le réseau entier. Les tests exercent aussi le débit nul, le reflux, un radicand négatif, la présence d’une deuxième maille, une injection non déclarée ou déclarée deux fois, une unité ou localisation erronée, les agrégats, une arrivée tardive, l’absence totale de pression et une injection manquante.

Dans le conteneur de développement, depuis `back` avec le dossier `docs` du dépôt accessible, exécuter

```sh
cargo test --locked -p gazflow-study --test mesh_estimation -- --nocapture
cargo test --locked -p gazflow-study --test state_estimation
```

La ligne `D02-MESH` publie les effectifs, erreurs, couverture, largeurs, discordances, résidus et temps mural de la boucle commune aux deux méthodes, incluant l’avancement du rejeu et les contrôles du banc. Ce temps exclut la construction de l’archive et la compilation. Il ne constitue pas un budget de cycle industriel.

## Résultats du 17 décembre 2026

Les six essais ont réussi. Le [relevé du banc](estimation-d02-mesh-results.json) conserve les chiffres avant arrondi et l’empreinte du protocole. Sur les **1 714 pressions cachées communes**, soit 857 instants aux nœuds D et E, l’instantané donne l’erreur absolue moyenne la plus faible. Les refus et le premier instant sans valeur antérieure sont exclus de ce seul calcul comparatif.

| Méthode | Erreur absolue moyenne commune, Pa |
| --- | ---: |
| Maintien du dernier résultat instantané disponible | 548,503 |
| Instantané robuste | 13,117 |
| Fenêtre causale | 15,486 |

Les indicateurs suivants portent sur **tous les résultats publiés** par chaque méthode. Les indices d’instant commencent à zéro.

| Indicateur | Instantané | Fenêtre |
| --- | ---: | ---: |
| Pressions cachées publiées sur 1 728 | 1 716 | 1 720 |
| Instants refusés | 310 à 313, 600 et 601 | 312, 313, 600 et 601 |
| Erreur absolue moyenne, Pa | 13,113 | 15,495 |
| Erreur absolue maximale, Pa | 36,831 | 50,331 |
| Demi-largeur nominale moyenne, Pa | 926,421 | 1 312,604 |
| Demi-largeur nominale maximale, Pa | 1 817,329 | 2 591,176 |
| Couverture observée | 100 % | 100 % |
| Instants signalés en discordance | 429 | 430 |

Les deux demi-largeurs de la fenêtre ont été recalculées par rejeu le 24 décembre 2026, après la correction `n/(n − 2)` du carré moyen des résidus de la fenêtre. Elles valaient 1 305,965 et 2 580,927 Pa, soit +0,51 % et +0,40 %. Le [relevé du banc](estimation-d02-mesh-results.json) porte ces deux valeurs et garde le temps mural du premier relevé. Les autres indicateurs sont identiques.

La fenêtre a reconstruit les indices 310 et 311 à partir d’un ancrage vieux respectivement de cinq et dix minutes. Elle a signalé un ancrage périmé aux indices 312 et 313. Les deux méthodes ont refusé de remplacer les injections manquantes ou mauvaises aux indices 600 et 601. Le contrôle distinct de persistance à 24 h a retrouvé exactement les pressions périodiques sans bruit.

Les deux méthodes ont respecté les seuils figés. Les résidus maximaux communs aux deux relevés valent 1,78 × 10⁻¹⁵ kg/s aux nœuds et 0,02205 Pa² sur les conduites. Le temps mural de la boucle commune a été de 0,437 s en profil de test Rust non optimisé, dans un conteneur limité à quatre processeurs, avec un seul fil d’essai. La couverture intégrale s’accompagne de demi-largeurs très supérieures aux erreurs observées, notamment en présence du biais. Elle ne démontre pas une calibration à 95 % sur mesures réelles.
