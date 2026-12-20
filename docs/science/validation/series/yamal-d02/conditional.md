# Contre-essai exploratoire avec état initial complet

Protocole fixé après le verdict Yamal D02 et avant lecture de la reprise
GazFlow. Les mêmes cibles ont déjà servi à noter l’essai protégé. Ce
contre-essai ne les rend pas inédites.

Prendre exclusivement la grille la plus fine prévue dans le [protocole de
reprise](../../transient/yamal/protocole.md), 242 mailles, 5 s. Vérifier
les références, l’ordre et la complétude, le pas et la conservation. Le
profil initial complet du simulateur de référence est donné à GazFlow, y
compris les six valeurs à masquer ensuite. Le programme des frontières est
connu. Ne pas utiliser d’autre instantané de référence, ni corriger
l’horloge. Les observations sont celles de l’essai protégé, bruit, biais,
lacunes et alarme calculée par la même méthode. Comparer aux 56 dates
communes à partir de la deuxième date. Aucune actualisation à partir des
estimations futures, aucun report des corrections vers le calcul suivant.

En chaque section x, abscisse relative, linéariser la perte de charge de
Darcy autour de la prévision dynamique G, avec les mêmes quatre modes
de débit B et la même constante K que dans l’essai protégé.

    δq(x) = B(x) δb
    δp(x) = [pG(0) δp(0) − K ∫₀ˣ qG(u) B(u) du δb] / pG(x)

L’intégrale utilise les trapèzes aux 122 points sortis par GazFlow.
Les corrections négligent l’inertie, qui reste présente dans la prévision.
Utiliser un a priori diagonal centré sur zéro, 10 kPa pour δp(0) et
2 kg/s par coefficient de débit. Ces échelles reprennent les plafonds
du témoin de reprise à titre d’hypothèse. Les écarts types de mesure
restent ceux du bruit injecté, 250 Pa et 0,12 kg/s. Aucun ajustement.

Comparer la prévision brute, une mise à jour par les trois débits seuls,
puis par les débits et les pressions valides. Résoudre les moindres
carrés pondérés avec l’a priori. Rapporter l’erreur moyenne absolue,
le maximum et la couverture nominale à 95 % par propagation de la
covariance. Conserver les deux estimateurs protégés comme repères. Une
rampe regroupe les trois observations dont l’intervalle de 1 440 s
précédent chevauche strictement sa durée, montée de 6 à 7 h et descente
de 15 à 16 h. Les dates après la montée immédiate sont donc incluses
jusqu’à 7 h 12. Il faut une amélioration stricte de l’erreur moyenne
des trois débits sur chaque rampe, à la fois sur la prévision brute et
sur la correction par les débits seuls, pour attribuer un gain aux
pressions. Conserver séparément les plafonds D02 de 5 000 Pa et
0,5 kg/s et la couverture de 90 % sur les 56 dates. Aucun résultat ne
remplace le verdict de l’expérience protégée.
