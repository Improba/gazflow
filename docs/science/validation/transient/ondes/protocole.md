# Essai de réfutation du transport caractéristique

Protocole propre à l'expérience, figé avant tout calcul des cas décalés. Aucun de ces critères ne se substitue au contrat R03 ni à une validation du moteur.

## Cas imposés

Conduite horizontale uniforme, longueur 1 600 m, diamètre 0,8 m, gaz idéal R = 500 J/(kg K) à 320 K, méthane pour la viscosité, rugosité 10⁻⁵ m, p₀ = 3 MPa, débit initial et débit aval nuls. Deux décalages de la rampe et de la fermeture prescrite seront essayés avec et sans frottement.

| Série | Début a (s) | Fin b (s) | Fermeture f (s) |
| --- | ---: | ---: | ---: |
| A | 5/128 | 2 + 5/128 | 6 + 89/128 |
| B | 3/128 | 2 + 3/128 | 6 + 95/128 |

La pression amont passe en rampe linéaire de p₀ à p₀ − 500 Pa de a à b puis reste constante jusqu'à f. À f on publie l'état ouvert puis on ferme. Mailles N = 32, 64, 128, 256. Pas nominal 1,5 Δx/c, tronqué uniquement aux changements a, b, f et aux observations 8, 12, 16 s, puis retour au pas nominal. Vitesse c = 400 m/s. La fermeture atteint l'aval à f + 4 s puis revient à l'amont à f + 8 s. La première onde de la rampe revient aussi à l'amont après 8 s. Aucun événement n'est déplacé pour aligner les fronts.

## Critères annoncés

* Sans frottement, comparer les moyennes par cellule à la projection exacte de la solution acoustique réfléchie. Avec frottement, comparer deux grilles successives après moyenne des paires de cellules fines. Ce dernier contrôle porte seulement sur l'autoconvergence.
* Pour chacun des deux champs p et q, calculer la moyenne spatiale des erreurs absolues puis le maximum des trois dates 8, 12, 16 s. Exiger, à chaque doublement permettant une comparaison, un rapport au plus égal à 1/√2, correspondant à un ordre 1/2 en norme L¹ pour un front discontinu. Publier chaque échec. La comparaison ponctuelle d'une discontinuité ne possède pas cette propriété. Publier séparément le maximum d'écart de pression aval aux fins de pas après 8 s sans frottement, convention de trace gauche à un saut, sans l'inclure dans ce critère.
* À chaque pas, exiger un écart de masse relatif au plus égal à 10⁻¹² pour chaque cellule et pour l'ensemble, rapporté au stock initial correspondant. Vérifier le cumul signé final rapporté au stock initial à 10⁻¹¹, la dérive de masse après fermeture à 10⁻⁷ kg et les débits de paroi à 10⁻⁹ kg/s. Sans frottement les deux invariants relatifs doivent rester entre −1 000 et 0 Pa, à 10⁻⁸ Pa près pour les arrondis.
* Contrôle indépendant du terme source turbulent seul. À ρ = p₀/c² et q initial de +1 puis −1 kg/s, intégrer pendant 20 s en 16, 32, 64 et 128 étapes égales. Comparer à q₀/(1 + λ |q₀| t/(2 D A ρ)), avec λ de Nikuradse. Le débit doit conserver son signe et décroître en module, la pression rester inchangée et l'erreur absolue diminuer au moins d'un facteur deux à chaque doublement.

Un seul échec suffit à réfuter la série de contrôles concernée. L'expérience ne qualifie ni le réseau ni la décision de fermeture sur pression calculée.
