# Variante causale par conservation locale, protocole de développement

Choix fait **après ouverture** des résultats Yamal D02 et du contre-essai
avec départ connu. Le témoin est exploratoire. La même trajectoire ne
constitue plus un jeu inédit. Figer ce texte et les deux programmes avant
la première notation. Produire un seul fichier de prévisions, conserver
son empreinte avant comparaison, ne pas adapter les hypothèses au score.

## Entrées et sorties

Lire uniquement le flux de sept canaux bruités du [premier essai](README.md).
Aucune lecture de la série de référence, de l’état initial complet, du
programme de soutirage ou d’une simulation de reprise dans le propagateur.
L’état initial entier est déduit de l’ajustement instantané de la première
date. Conserver le filtrage des pressions aberrantes et le budget de
fraîcheur de la fenêtre. La méthode avance à réception de la ligne i,
en réestimant la courbe de soutirage de l’intervalle écoulé uniquement.
Elle ne republie aucune ancienne date. L’état propagé devient la condition
initiale de l’intervalle suivant.

## Propagation

Sur la conduite idéale, horizontale et à frottement constant du premier
essai, utiliser la masse par unité de pression Vᵢ = A ℓᵢ / c², où ℓᵢ
est la demi-somme des deux longueurs adjacentes, nulle contribution du côté
extérieur aux extrémités. Les pressions sont aux nœuds, les débits aux
milieux des tronçons, décalés d’un demi-pas en temps. Partir du débit
initial ajusté au milieu de chaque tronçon, sans correction de demi-pas.
La grille retient les positions paires de 0 à 60, puis impaires de 63 à 121.
Le pas h vaut 5 s, soit 288 pas par intervalle reçu. La limite acoustique
c h / min(Δx) reste inférieure à 1.

    a = h λ c² / [2 D A (pᵢ + pᵢ₊₁)]
    q⁺ + a (q⁺)² = q⁻ − a (q⁻)² + h A (pᵢ − pᵢ₊₁) / Δx
    Vᵢ (pᵢⁿ⁺¹ − pᵢⁿ) = h (q⁺gauche − q⁺droite)

Les signes + et − indiquent les demi-pas. Résoudre directement la racine
positive et refuser les pressions ou débits non positifs. À l’aval, imposer
le soutirage au demi-pas. À l’amont, imposer une évolution linéaire de la
pression entre lectures et déduire le débit de la première demi-maille.
Vérifier sur chaque propagation la différence entre la variation totale
de stock et l’intégrale des flux de frontière, plafond 10⁻⁵ kg. Pour
synchroniser les débits à la date courante, calculer le demi-pas de
quantité de mouvement à pression courante, sans lecture future. Prendre
la moyenne temporelle des deux demi-pas. Le débit dans une section se
déduit du flux entrant diminué de l’accumulation dans la moitié amont du
volume nodal. La dérivée de pression y est supposée uniforme. Aucune
interpolation directe des observations intérieures n’entre dans cette loi.

## Inversion du soutirage

Avec u entre 0 et 1 sur l’intervalle et q₀, q₁ les deux dernières lectures
à l’aval, imposer la famille lisse

    q(u) = (1−u) q₀ + u q₁ + 4 u (1−u) [b₁ + (2u−1) b₂].

Les deux fonctions sont nulles aux extrémités. Elles modélisent une
courbure et une dissymétrie sans date de rupture imposée. L’écart type
a priori des corrections, centrées sur zéro, vaut s = max(1 kg/s,
|q₁−q₀| / 3) et 2s respectivement. Deux itérations de Gauss-Newton à
partir de zéro, jacobienne par différences avant de 1 kg/s, puis une
propagation avec les coefficients corrigés. Les résidus mesurés sont
les débits actuels q0 et q81 à 0,2 kg/s, et les variations des pressions
p40, p81 et p121 à 500 Pa si disponibles et retenues aux deux dates.
Les variations réduisent l’influence d’un décalage permanent du maillage.
Aucune différence entre cible et prédiction ne sert à la correction.

Sans pressions, maintenir la pression amont et corriger le soutirage à
partir des seuls débitmètres disponibles. Suspendre la restitution après
1 440 s sans ancrage de pression. Sans débits, maintenir le dernier
soutirage pour la propagation interne mais ne publier aucune estimation.
Ces états internes persistent après les trous et peuvent dégrader les
estimations suivantes. Un manque initial ou un autre masque est refusé.

Le rapport donne le déterminant de la matrice normale des seules
observations divisé par le carré de sa trace. Un résultat proche de zéro
signale une mauvaise séparation des deux modes. La régularisation fournit
un résultat conditionnel même dans ce cas. L’incertitude linéarisée
utilise la dernière jacobienne, l’inverse de la matrice normale régularisée
et les planchers antérieurs de 2 500 Pa et 0,75 kg/s. Elle ne propage pas
la covariance complète de l’état initial et des conditions imposées.
Chaque sortie reste étiquetée incertaine.

## Critères et notation unique

Réutiliser les [seuils gelés](protocol.json) de la fenêtre sur les six
cibles. Comparer les MAE au maintien strictement antérieur aux 56 dates
communes. Sur les 58 restitutions, vérifier les maxima de 5 000 Pa et
0,5 kg/s, la couverture minimale de 90 %, les refus 25 et 49, l’âge des
pressions et la détection exacte du biais. Le gain de débit exige également
une MAE strictement inférieure à celle de la fenêtre protégée pour chacune
des trois sections pendant chacune des deux rampes. Seul l’évaluateur
connaît le découpage des rampes du [contre-essai](conditional.md).
Chaque groupe ne contient que trois dates. Ni une amélioration ni un
succès aux seuils ne qualifient les mesures terrain.
