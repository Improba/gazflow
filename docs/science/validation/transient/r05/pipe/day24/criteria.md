# R05, protocole de reprise sur 24 h

Ce prolongement du [témoin initial](../criteria.md) conserve les deux
volumes, les capacités et les lois de pression, de débit et de frottement.
Il ne s’applique qu’au cas de déstockage sans onde ajoutée au départ.
Le réservoir contient initialement 18 000 kg, la conduite 9 000 kg.
Les trois grilles sont figées avant intégration.

| Pas en s | Cellules | Pas sur 24 h | Pression réservoir au premier pas après le contact, Pa | Débit de transfert à ce pas, kg/s |
|---:|---:|---:|---:|---:|
| 300 | 4 | 288 | 1 170 145,530158 | 5,996765996494 |
| 150 | 8 | 576 | 1 125 292,650917 | 5,986993292575 |
| 75 | 16 | 1 152 | 1 103 072,461014 | 5,949114576516 |

Ces trois prévisions du [témoin discret](characteristics.py) se rapportent
à des instants différents. La demande reste de 5 kg/s. L’apport extérieur
vaut 2 kg/s pendant 5 400 s, puis 8 kg/s pendant 5 400 s, puis 5 kg/s
jusqu’à la fin de la journée. La commande change immédiatement après la
fin du pas concerné, sans réinitialiser la conduite ni le réservoir.

| Fin de phase, s | Apport cumulé, kg | Livraison cumulée, kg | Stock total, kg |
|---:|---:|---:|---:|
| 5 400 | 10 800 | 27 000 | 10 800 |
| 10 800 | 54 000 | 54 000 | 27 000 |
| 86 400 | 432 000 | 432 000 | 27 000 |

## Admissibilité de la commande continue

Le contact à 5 400 s doit retrouver 7 200 kg dans le réservoir et 3 600 kg
dans la conduite, à 1 080 000 Pa absolus. Le débit de la conduite à cet
instant est 4 + u kg/s avec u = x/L. Couper la simulation ici ne permet
pas de conclure sur l’effet d’une réalimentation. Maintenir 2 kg/s doit
rester refusé. Un profil de reprise qui restaure le bilan sur la journée
peut aussi manquer de gaz entre deux instants de sortie.

**Contre-exemple.** Un apport constant de 5,2 kg/s après le contact donne
exactement 432 000 kg en 24 h. Notons s le temps écoulé depuis le contact,
k = Sc/V et τ = 2L/c = 1/k le temps d’aller-retour acoustique. Avant le
second retour, la variation de la masse du réservoir au-dessus du minimum
dans la solution libre sous apport F est

```text
z = max(0, ks − 1)
Δm = (F − 2) / k × [1 − exp(−ks) + 2(1 − (1 + z) exp(−z))] − 2s.
```

En effet, par rapport à la poursuite du déstockage, le supplément de
masse y = Δm + 2s modifie le débit d’entrée de la conduite de k y avant
le retour. L’onde réfléchie à débit de sortie fixé soustrait ensuite
2k y(s − τ) à ce débit. Intégrer y′ + k y = F − 2, puis y′ + k y =
F − 2 + 2k y(s − τ) donne l’expression précédente. À s = 1,15/k,
soit 59,385745 s, F = 5,2 donne Δm = −2,481207 kg. Le modèle sans
saturation ne peut donc pas servir de référence admissible dans ce cas.

**Commande retenue.** Avec F = 8, la solution affine particulière après
le contact a un débit 6 − u kg/s, une pression uniforme augmentant de
300 Pa/s et une masse de réservoir augmentant de 2 kg/s. Avec F = 5,
elle a un débit 5 kg/s et une pression uniforme constante. À chaque
changement de commande, la solution complète conserve son état et peut
être décomposée en cette solution particulière et des ondes libres.

Un écart initial de débit a(1 − u) sans écart de pression produit une
onde libre de masse totale nulle. Notons m, ρ, q les perturbations de
masse du réservoir, de masse volumique et de débit dans la conduite.
L’énergie quadratique

```text
E = m²/V + S ∫ ρ² dx + (1/(c² S)) ∫ q² dx
```

est conservée par les deux équations linéaires. L’intégration par parties
annule les termes de bord puisque m = Vρ(0), m′ = −q(0) et q(L) = 0.
Comme S ∫ρ dx = −m, Cauchy-Schwarz donne
m² (1/V + 1/(SL)) ≤ E = a² L/(3 c² S), donc |m| ≤ 12,172 |a| en kg
pour a exprimé en kg/s. Appliquée à la dérivée temporelle de cette onde,
la même estimation donne |m′| ≤ |a|. En effet, au départ m′ = −a,
ρ′ = a/(SL) dans la conduite et q′ = 0. Le saut éventuel des dérivées
au raccord n’apporte pas de masse ni d’énergie ponctuelle.

La première onde a pour amplitude a = −2. Le transfert du réservoir
vers la conduite reste donc entre 4 et 8 kg/s pendant la recharge.
La masse du réservoir croît dès le départ et ne redescend pas sur cette
phase. Le second changement ajoute a = 1, d’où un transfert compris
entre 2 et 8 kg/s en maintien. L’écart maximal à la masse affine reste
inférieur à 36,52 kg, très inférieur à la marge haute de 2 000 kg.
Ces bornes utilisent l’acoustique idéale sans dissipation. Elles ne
prouvent pas l’admissibilité d’une installation réelle.

## Témoin numérique et refus

Le [calcul indépendant](characteristics.py) résout les équations
discrètes directement dans les variables w± = q ± Sp/c. Pour le pas h
et la longueur Δx, poser b = 1/(1 + 2ch/Δx) et A = 1 − 2b. La nouvelle
valeur w+ en aval de chaque maille est A fois sa nouvelle valeur amont
plus b fois la somme de ses deux anciennes valeurs. Pour w− le sens
est inversé. Le débit de sortie fixé **et** le bilan du réservoir ferment
ces deux récurrences par une équation linéaire en débit amont. Le témoin
part uniquement du profil analytique de contact. Le calcul Rust conserve
sa recherche de débit par encadrement avec seize évaluations au maximum.
Cette comparaison contrôle la résolution des équations du schéma.
Elle ne confond pas l’amortissement d’Euler avec celui d’une conduite réelle.

Les [critères initiaux](../criteria.md) restent applicables à tout pas
et en cumul, y compris au changement de régime. Écart de raccordement
au plus 10⁻¹¹ kg/s. Débits de port et profils à 10⁻⁹ kg/s, pressions à
0,001 Pa, stocks et masses cumulées à 10⁻⁶ kg face au témoin discret.
Résidu de conduite au plus 10⁻⁸ kg par pas et 10⁻⁷ kg en cumul. Résidus
du réservoir, du transfert et de l’ensemble strictement inférieurs à
10⁻⁶ kg par pas et en cumul. Aucune masse ne doit sortir des bornes.
Rejeter tout manque de service ou apport non admis au-delà de 10⁻⁹ kg
par pas. Un seul premier contact est permis à 5 400 s, encadré à 0,1 s.
B07 doit retrouver exactement ce contact à l’origine du pas de reprise,
suivi d’une augmentation stricte du stock sans second contact. Tout autre
contact ou une substitution du profil initial entraîne le refus.
