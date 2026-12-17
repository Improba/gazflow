# R05 · Critères du banc à conduite avec accumulation

Ces valeurs sont définies avant l’essai du couplage. Elles prolongent
les [critères du banc sans volume](../criteres.md). Aucun seuil du moteur
n’est modifié.

## Référence analytique

Le réservoir contient 18 000 kg, entre les bornes 7 200 et 20 000 kg.
Son volume V vaut 1 000 m³. Les deux ports sont limités à 10 kg/s.
La conduite horizontale de longueur L = 10 000 m et de section
S = 0,05 m² contient initialement 9 000 kg. Pour les deux ouvrages le
gaz est idéal isotherme, c² = RT = 150 000 J/kg à 300 K. Les pressions
sont absolues. L’inertie locale est conservée. Frottement, convection,
gravité, échanges thermiques calculés et mélange sont exclus.

Avec le débit q positif du réservoir vers la charge et la position
réduite u = x/L, les équations à satisfaire sont

```text
∂p/∂t + c²/S ∂q/∂x = 0
∂q/∂t + S ∂p/∂x = 0
m = V p(0,t)/c²
dm/dt = 2 − q(0,t)
q(L,t) = 5
```

La solution préparée en déstockage est p = 2 700 000 − 300 t en Pa,
q = 4 + u en kg/s. Le profil initial est déjà en régime de déstockage.
Le réservoir cède 2 kg/s nets et la conduite 1 kg/s. L’injection
extérieure fournit les 2 kg/s restants.

| t (s) | Réservoir (kg) | Conduite (kg) | Pression (Pa) | Injecté (kg) | Transféré (kg) | Livré (kg) |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 18 000 | 9 000 | 2 700 000 | 0 | 0 | 0 |
| 3 600 | 10 800 | 5 400 | 1 620 000 | 7 200 | 14 400 | 18 000 |
| 5 400 | 7 200 | 3 600 | 1 080 000 | 10 800 | 21 600 | 27 000 |

Comparer trois couples pas en secondes et nombre de cellules par
conduite, (300, 4), (150, 8), (75, 16). Contrôler chaque point du
profil et les masses à chaque pas. Pour cette solution affine, aucun
ordre de convergence n’est déduit des arrondis. La première contrainte
doit être celle de masse minimale. Son intervalle de largeur au plus
0,1 s doit contenir 5 400 s à l’arrondi près. Aucun état suivant ne
peut être accepté à demande inchangée sur ce banc. Avec alimentation
et demande toutes deux égales à 5 kg/s et profil initial uniforme à
5 kg/s, les deux stocks doivent rester constants.

**Contre-exemple.** Débiter au réservoir les 5 kg/s de livraison donnerait
7 200 kg dès 3 600 s. Avec les 5 400 kg présents dans la conduite, cela
laisserait 12 600 kg contre 16 200 kg exigés par le bilan global. Le
défaut signé de −3 600 kg doit être rejeté.

## Onde de contrôle

Superposer à la première solution le mode propre d’amplitude H = 1 500 Pa

```text
p' = H cos(z(1 − u)) sin(ωt)
q' = S H/c sin(z(1 − u)) cos(ωt)
ω = cz/L
sin(z) + 2z cos(z) = 0, π/2 < z < π
```

La condition sur z est la conservation au réservoir. Elle donne
z ≈ 1,8365972031521256. La perturbation de stock de conduite vaut
SLH sin(z) sin(ωt)/(c² z). Le bilan total reste 27 000 − 3t kg.

| t (s) | Pression réservoir (Pa) | Pression aval (Pa) | Débit amont (kg/s) | Réservoir (kg) | Conduite (kg) |
|---:|---:|---:|---:|---:|---:|
| 0 | 2 700 000 | 2 700 000 | 4,186848680 | 18 000 | 9 000 |
| 8 | 2 697 387,688103 | 2 698 408,246521 | 4,157403921 | 17 982,584587 | 8 993,415413 |
| 16 | 2 694 842,291025 | 2 696 561,756169 | 4,078349814 | 17 965,615273 | 8 986,384727 |

Comparer jusqu’à 16 s les couples (1, 16), (0,5, 32), (0,25, 64).
Les erreurs maximales absolues sur les pressions et débits de tous les
points et sur chacun des deux stocks doivent diminuer à chaque division
du pas et de la longueur de maille par deux. Le rapport erreur fine sur
erreur précédente ne doit pas dépasser 0,60. Au dernier raffinement,
erreurs ponctuelles maximales au plus égales à 1,25 % de H et de SH/c,
erreur de chaque stock au plus de 0,1 kg. Euler implicite est attendu
d’ordre un sur cette famille. Les contrôles de phase et d’amplitude sur
une période du [banc B05](../../b05/README.md) restent indépendants.

## Bilans et refus

Pour toutes les chroniques, exiger séparément une erreur absolue par
pas et en cumul strictement inférieure à 10⁻⁶ kg pour le réservoir, le
transfert et le bilan global. Le résidu de conduite doit rester au plus
à 10⁻⁸ kg par pas et 10⁻⁷ kg en cumul. Exiger une concordance des débits
de port à 10⁻⁹ kg/s, de la pression amont à 0,001 Pa et des stocks de
conduite intégrés sur les mailles à 10⁻⁶ kg. Sur les profils sans onde,
imposer aussi 10⁻⁶ kg aux stocks et transferts cumulés face à la solution
exacte, 0,001 Pa aux pressions et 10⁻⁹ kg/s aux débits. Les écarts de
discrétisation de l’onde ne changent aucun critère de bilan.

Toute absence de solution admissible avant un pas, tout reflux demandé
au réservoir, saturation non résolue, contact intérieur ou échec de
résolution doit empêcher l’acceptation du pas. Le banc s’arrête au
premier contact sans calculer le service après saturation.
