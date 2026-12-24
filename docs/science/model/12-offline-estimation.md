# Estimation hors ligne en conduite quasi stationnaire

**Mesures absentes et perte du site de collecte.** Pour une perte
de débitmètres sur un maillage passif, voir la [reconstruction de
plusieurs injections](../validation/estimation54/README.md). Pour une
perte du support, voir la [reprise après confirmation distante](../../testing/reprise54/README.md).
Le secours relit les actions enregistrées et n’invente aucune mesure.

[Reprise transitoire sur GasLib-582](../validation/planning/replan49/README.md) · Ce banc distinct reconstitue deux consignes et un débit. L’heure de réception limite les données utilisables. La précision des pressions cachées et celle du stock sont évaluées séparément.

[Bilan secondaire sur les débits locaux](../../testing/surveillance47/methode.md) · Deux intervalles consécutifs, contrôle global tenant compte des stocks et diagnostic séparé du verdict.

[Option de protection en cas de conflit entre sondes](d02-fenetre-conflit.md) · [Recette sur trois journées](../../testing/observation-prevision-r12.md)

Le module `gazflow_study::state_estimation` prend un [rejeu D01](../../testing/replay-d01.md), la position des manomètres sur une conduite horizontale et son coefficient de perte `K` connu. Le débit `q` est signé de l’amont vers l’aval et supposé uniforme. Pour un point d’abscisse relative `f`, la relation analytique est `p(f)² = p(0)² − f K q |q|`, avec les pressions absolues en Pa et `q` en kg/s. [Modèle de conduite](02-pipe.md) · [Recette R12](../../testing/estimation-d02.md)

## Observabilité et estimation

À l’instant de décision, une mesure de débit et une mesure de pression absolue ponctuelles suffisent à identifier la pression amont et la pression aval. Des débits seuls laissent une constante indéterminée en pression au carré. Sans débit, une pression directement mesurée à l’amont demeure identifiable. Une pression située dans la conduite ne suffit plus à reconstruire l’aval. Les quantités indéterminées sont absentes du résultat. Un radicand non positif est signalé, sans correction de la géométrie ni du débit.

Chaque pression disponible est ramenée à l’entrée par la loi de conduite. La méthode instantanée résout la condition de stationnarité de la somme des pertes de Huber, dont les résidus sont normalisés par l’incertitude de mesure propagée. Une mesure `suspect` reçoit trois fois l’écart-type après application du plancher du manomètre. Les mesures manquantes, mauvaises ou agrégées sont exclues. La discordance entre deux manomètres, au-delà de quatre écarts-types combinés, déclenche un diagnostic de conflit. À qualité et incertitude identiques, ce test ne permet pas de désigner l’instrument fautif.

Ce seuil de 4σ s’applique à chaque paire et à chaque ancrage, sans correction pour le nombre de comparaisons. En méthode fenêtre, un seul ancrage en conflit suffit à signaler l’état courant. Sans aucun défaut, la probabilité d’au moins un conflit croît donc avec le nombre d’ancrages de la fenêtre. Une simulation Monte-Carlo de l’audit des études, avec trois sondes de même écart-type et sans biais, donne environ 1,6 × 10⁻⁴ par ancrage. Pour toute la fenêtre, elle donne environ 0,1 % pour 5 ancrages (recette actuelle, 240 s à 60 s), 1,1 % pour 60, 16 % pour 900 (15 min à 1 s) et 50 % pour 3 600 (1 h à 1 s). Ces chiffres sont simulés et non mesurés sur données réelles. Pour une cadence d’une seconde, un seuil corrigé de Šidák par fenêtre conviendrait mieux : `z* = Φ⁻¹(1 − α / (2k))` pour k comparaisons, soit environ 4,9 pour k = 2 700 et α = 10⁻³. Il n’est pas implémenté, car il modifierait les diagnostics des recettes publiées.

La méthode en fenêtre ajuste une droite pondérée aux pressions amont reconstruites par le même ajustement robuste à chaque instant admissible. Elle extrapole au temps de décision avec une limite d’âge explicite sur le dernier ancrage. La fenêtre gère les mesures irrégulières et ne prend que des échantillons déjà reçus à l’heure de décision. En l’absence de débit au temps de décision, elle peut publier la pression amont, avec son statut, et laisse la pression aval indéterminée. Le débit passé n’est jamais substitué au débit courant.

## Calibration et incertitude

La calibration du décalage d’un manomètre est la médiane des différences entre sa pression et celle attendue à partir du débit et de la sonde amont de référence. Elle utilise un intervalle antérieur disjoint, au moins trois coïncidences ponctuelles par sonde et des mesures `good`. L’échelle de l’incertitude de calibration vaut `1,253 × 1,4826 × MAD / √n`, l’erreur-type asymptotique de la médiane pour des écarts indépendants et gaussiens. À petit échantillon, cette formule sous-estime l’incertitude. Une simulation gaussienne de l’audit des études donne une couverture de ±1,96σ̂ de 65 % à n = 3, 78 % à n = 5, 89 % à n = 10 et 93 % à n = 30. Ce minimum de trois coïncidences est une limite connue, non corrigée. Les sources de l’estimateur (`state_estimation.rs` et `state_estimation/mesh.rs`) sont figées par empreinte SHA-256 dans le protocole de la [série D02 dynamique](../validation/series/d02-dynamic/README.md), à cause des tirages à l’aveugle. Relever le minimum à dix, ou plus, demande une décision de l’auteur de ce protocole. Les écarts autocorrélés, par exemple une dérive lente de transmetteur, réduisent encore l’information. Avec des écarts AR(1) de coefficient 0,9 sur 120 coïncidences, σ̂ est en moyenne 3,8 fois trop petit. Un effectif effectif `n (1 − ρ₁)/(1 + ρ₁)` ou un bootstrap par blocs corrigerait ce point. Il n’est pas implémenté, pour la même raison. Sur le banc R12, à bruit indépendant, n = 118 donne σ̂ = 5,8 Pa, ajouté en quadrature au plancher de la sonde. La fin de l’intervalle est aussi l’instant de rejeu auquel la calibration est calculée. Les lectures de calibration sont exclues de la fenêtre d’estimation courante. L’offset reste fixe pendant le rejeu, même si une discordance survient ensuite.

Le calcul propage les échelles d’incertitude de mesure, de calibration et de débit par dérivation locale. Pour les termes partagés, les échelles s’additionnent au lieu de supposer leur indépendance. Le conflit entre sondes élargit l’intervalle au minimum à la dispersion des pressions ramenées à l’amont. La fenêtre tient compte de l’influence de chaque instant dans la régression, du résidu d’ajustement et de la durée depuis le dernier ancrage. Le terme résiduel est le carré moyen pondéré `Σ wᵢ rᵢ² / Σ wᵢ`, sans correction des degrés de liberté. Avec des poids inverses des variances, `E[Σ wᵢ rᵢ²] = (n − 2) σ₀²`, car la droite consomme deux degrés de liberté. Le terme résiduel est donc sous-estimé d’un facteur `√((n − 2)/n)`, soit 0,71 à n = 4 et 0,77 à n = 5. Cette limite connue n’est pas corrigée. Les sources de l’estimateur (`state_estimation.rs` et `state_estimation/mesh.rs`) sont figées par empreinte SHA-256 dans le protocole de la [série D02 dynamique](../validation/series/d02-dynamic/README.md), à cause des tirages à l’aveugle. Une correction `n/(n − 2)` a été mesurée sans être retenue. Elle élargirait les demi-largeurs publiées de 0,5 à 0,7 % : demi-largeur p95 de la fenêtre de 2 720,805 à 2 739,846 Pa sur la recette R12, et de 2 707,374 à 2 723,144 Pa sur le profil R12 périodique. La demi-largeur publiée vaut 1,96 fois l’échelle ainsi obtenue. Il s’agit d’un intervalle nominal, sans garantie statistique de couverture.

Cet intervalle est très conservateur. L’échelle d’un ancrage est la moyenne pondérée des σᵢ des sondes, non l’erreur-type `(Σ σᵢ⁻²)^−½` : elle ne diminue pas avec le nombre de sondes. Pour deux sondes à 20 et 50 Pa, elle vaut 24,1 Pa au lieu de 18,6 Pa. Pour trois sondes à 20 Pa, elle vaut 20 Pa au lieu de 11,5 Pa. Les termes s’additionnent ensuite linéairement. Sur la recette R12, la couverture atteint 100 % avec une demi-largeur p95 proche de 1 900 à 2 700 Pa, pour une erreur absolue moyenne d’environ 35 Pa. Le critère de recette, une couverture d’au moins 90 %, est unilatéral. Il détecte des intervalles trop étroits, jamais des intervalles trop larges. Il ne valide donc pas l’incertitude publiée, seulement qu’elle n’est pas sous-estimée sur ce banc. Une recette future pourrait publier aussi la demi-largeur médiane, le rapport demi-largeur sur erreur et le score d’intervalle de Winkler, sans modifier les protocoles gelés.

Un débit sans écart-type déclaré, `uncertainty_stddev = 0`, est pris comme exact par l’estimateur de conduite. Le terme `K |q| σ_q / p` disparaît alors de l’intervalle aval. Sur la conduite R12, `K = 2,2 × 10⁸ Pa²/(kg/s)²`, `q ≈ 11 kg/s` et `p ≈ 6 MPa` : un écart-type réel de 0,05 kg/s ajouterait environ 20 Pa à l’échelle aval. Un écart-type nul reste accepté pour un débit, sur la conduite comme sur le [maillage](estimation-d02-mesh.md). Cette limite connue n’est pas corrigée. Les sources de l’estimateur (`state_estimation.rs` et `state_estimation/mesh.rs`) sont figées par empreinte SHA-256 dans le protocole de la [série D02 dynamique](../validation/series/d02-dynamic/README.md), à cause des tirages à l’aveugle. Le générateur synthétique de la recette R12 déclare d’ailleurs ce débit exact. Il reste donc à l’appelant de déclarer l’incertitude de ses débits. Les motifs de faible confiance sont publiés avec les grandeurs numériques disponibles.

Le modèle porte sur un tronçon de coefficient connu, avec une seule variable de débit et un degré de liberté en pression. La [reconstruction en réseau passif maillé](estimation-d02-mesh.md) possède son propre modèle d’observation. Les mesures agrégées, les commandes d’ouvrages et les régimes compressibles transitoires demandent encore une analyse d’observabilité et une covariance adaptées. L’étude reste en rejeu isolé. [Résultats et durée de calcul](../../testing/estimation-d02-results.md)

## Vérifier une livraison avec un volume tampon

Sur le [banc de deux tronçons](../../testing/surveillance42/README.md),
le [contrôle de bilan](../../../back/crates/gazflow-study/src/surveillance.rs)
porte sur une moyenne de 60 s. Une mesure de pression à l’instant final
ne remplace pas un inventaire de masse. La difficulté d’estimer le stock
variable et les incertitudes de comptage en conduite de gaz est discutée
dans l’[étude de la PHMSA, pages 189 et 205](https://www.phmsa.dot.gov/sites/phmsa.dot.gov/files/docs/technical-resources/pipeline/16691/leak-detection-study.pdf#page=189).
Les bornes ci-dessous sont celles du banc.

Supposons un volume récepteur sans autre apport ni perte. Sa masse mesurée
est M en kg. Le débit moyen livré doit être compatible avec

```text
q_livré = q_consommé + [M(t) − M(t − 60 s)] / 60 s
```

Avec une erreur absolue maximale de 0,5 kg par stock et de 0,025 kg/s
sur la consommation, l’erreur maximale propagée sur ce bilan est
0,025 + 2 × 0,5 / 60 = 0,04167 kg/s arrondie par excès. Pour le comparer
à un compteur à ±0,025 kg/s, additionner encore sa borne. Aucune hypothèse
d’indépendance statistique n’intervient. Un stock absent, négatif ou arrivé
plus de cinq secondes après sa propre clôture empêche ce contrôle. Il faut
une moyenne sur le bon intervalle et au moins un compteur local. Si une
mesure disponible contredit le bilan, la section aval reste indéterminée.
Le bilan indépendant ne corrige jamais le débit local.

Séparément, une seconde mesure de stock par tronçon peut suppléer la voie
principale manquante. Deux voies qui diffèrent de plus de 1 kg invalident
le stock du tronçon. Une cause commune peut biaiser toutes les mesures dans
le même sens. Seule la diversité effective des observations permet de lever
certaines ambiguïtés. Les seuils de confirmation du détecteur restent ceux
du [banc initial](../../testing/surveillance40.md).

## Index de masse

Le [banc de deux tronçons](../../testing/surveillance45/README.md) accepte
les voies facultatives `total_entry`, `total_middle` et `total_exit`.
Chaque voie est un index de masse cumulé croissant, exprimé en kg,
indépendant du débit mesuré. Les intervalles d’écoulement inverse sortent
du domaine de cette hypothèse. Pour une minute de 60 s, on calcule

```text
q_index = [I(t) − I(t − 60 s)] / 60 s
borne_index = (0,5 kg + 0,5 kg) / 60 s
```

La compatibilité de deux débits exige que l’écart absolu ne dépasse pas
la somme de leurs bornes. Le débit local reste la grandeur retenue pour
le bilan. Une voie déclarée exige deux index ponctuels de bonne qualité,
disponibles chacun au plus tard 5 s après sa propre date, positifs ou
nuls et inférieurs ou égaux à 2⁵⁰ kg. Cette limite numérique garde un
espacement binaire d’au plus 0,25 kg. La borne indiquée suppose que la
quantification est déjà incluse dans l’erreur de lecture. Une baisse
rend l’intervalle inexploitable. Une remise à zéro entre deux relevés qui
laisserait néanmoins un index croissant pourrait échapper à ce contrôle.

Au point intermédiaire, le même contrôle vaut pour les deux tronçons.
À la sortie, l’index peut corroborer un compteur local même si la mesure
du volume tampon manque. Tout témoin disponible doit rester compatible
avec l’index et avec les autres mesures. Une contradiction bloque le
bilan du tronçon concerné. Sans index déclaré, les critères précédents
s’appliquent. L’index ne remplace jamais le débit local.

Le [moteur](../../../back/crates/gazflow-study/src/surveillance.rs) inclut
`register_checks` dans le reçu uniquement en présence d’index. Pour chaque
point déclaré, `consistent` indique l’accord avec l’index, `conflict`
une contradiction, `unavailable` une variation inexploitable et
`missing_meter` l’absence de débit local malgré deux index utilisables.
Une compatibilité ne prouve ni l’indépendance des instruments ni l’absence
de perte. Les lectures qui partagent une même erreur peuvent s’accorder.

## Disponibilité des bilans par tronçon

Chaque reçu de `replay-shift` sépare les tronçons pour lesquels le moteur
a calculé un bilan (`balances`) de ceux sans bilan (`unobservable_sections`).
Les deux groupes sont disjoints et couvrent exactement l’amont et l’aval.
La première clôture est l’amorçage. Pour les autres, la durée sans bilan
sur un tronçon est la somme des intervalles de 60 s dont le bilan manque.
Le total du réseau compte une seule fois les minutes communes. Un verdict
indéterminé peut aussi provenir d’un bilan disponible dont l’incertitude
ne permet pas de trancher. Les stocks indépendants peuvent rester utilisables
lorsqu’il manque une prévision de pression.

Le [lecteur de disponibilité](../../testing/surveillance46/README.md)
regroupe les clôtures consécutives du même tronçon. Pour une série k à j
inclus, la durée est (j − k + 1) × 60 s. Une réception plus de 60 s après
la clôture ne modifie pas cette durée. Les cycles engagés sans reçu sont
comptés séparément. Un reçu déjà livré peut rester sans acquittement.
