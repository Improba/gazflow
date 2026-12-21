# Six décisions d’ingénierie mises à l’épreuve

[Essais complémentaires du 21 décembre](essais-reprise.md) · Les contrôles de reprise, de prévision, de pression et de transmission ont été étendus. Les six lots partiels et les quatre recettes de remplacement restent ouverts.

**Bilan du 21 décembre 2026.** Les six séries ont été exécutées. Les résultats
distinguent les décisions que l’on peut reproduire sur un banc et celles qui
restent risquées en exploitation. Les [23 usages](parite-donnees-publiques.md)
gardent 22 témoins reproductibles. Les six lots partiels sur 54 et les
quatre recettes de remplacement restent ouverts.

| Question de l’ingénieur | Résultat et preuve | Limite de décision |
|---|---|---|
| 1. Faut-il relever la consigne demain ? | [Trois programmes de 48 h sur GasLib-582](../science/validation/planning/actif40/README.md) conservent le service aux 129 sorties et restituent le stock. Deux hausses économisent 75,48 € à prix fixe. Avec les deux matinées majorées, le maintien coûte 5,62 € de moins. | Si seul le second matin est majoré, renoncer à la hausse de J2 économise 2,81 € face aux deux hausses. Les prix sont fictifs, le calendrier est connu dès le départ et le gaz est homogène. |
| 2. Peut-on se fier à l’alarme reçue ? | Sur le [rejeu horodaté](../testing/surveillance40.md), le compteur tiers et le miroir permettent de recevoir deux alertes sur quatre en 67 s après la première clôture concernée, soit 127 s après le début de l’intervalle. Trente messages uniques sont reçus dans l’ordre. | Une alerte reste ambiguë. Le détecteur s’abstient 20 minutes sur 30. Aucune fausse alarme sur 17 minutes négatives, puis deux minutes de fausse alarme avec un biais commun dans la contre-épreuve. La prévision de la veille perd face à la persistance. |
| 3. À quel instant réduire une pointe ? | La [cuve reliée au régulateur](../science/validation/transient/manoeuvres40/README.md) atteint sa limite vers 5,56 s à 7 kg/s. Réduire à 3 kg/s à 5 s sert 68 kg en 16 s. Le régulateur revient en pression vers 13,78 s. | La baisse arrive après un temps de propagation. Le banc idéal vérifie trois maillages et une référence par caractéristiques. La nouvelle demande est inférieure à l’ancienne. |
| 4. Le grand réseau est-il exploitable ? | Le [calcul sur 4 197 nœuds](../science/validation/transient/c05/echelle40/README.md) couvre 4 466 liaisons et 4 292 cellules. Des commandes modifiées alimentent les secteurs isolés et ramènent les écarts de 59 à 39. | Il reste 38 plafonds nodaux et une limite de débit en défaut. Même après modification des 39 limites, deux pressions passent sous le minimum à 4 h 25. Les dérivations du scénario strict restent incompatibles. |
| 5. Peut-on étendre le diagnostic d’hydrates ? | [Deux séries expérimentales](../science/validation/hydrates-e08/validation40/README.md) donnent 22 points compatibles sur les 22 dans le domaine. Six autres sont en bandes exclues et neuf hors pression. | La rosée calculée est trop basse de 4,11 et 4,43 K sur deux points distincts. Garder une rosée fournie et les deux exclusions. |
| 6. Peut-on simuler une rupture ? | Le [prototype ramifié](../science/validation/transient/e06/rupture40/README.md) rejette 7,224 kg en 449,36 ms sans frottement et 5,112 kg avec frottement. Sur un [autre banc, tube en acier](../science/validation/transient/e06/detente/thermique40/README.md), l’erreur moyenne absolue de 42 délais passe de 0,994 à 0,352 ms. | Le tube retrouve aussi les 13 absences de franchissement. Le prototype en gaz parfait conserve quatre faux passages sur azote. Il manque une expérience des deux branches après réflexion. Le produit refuse toujours la rupture. |

## Temps de calcul et contrôle du stock

Le [cas de 135 nœuds avec recharge](../science/validation/transient/b13/pointes/campagne/stock/grilles.md) prend
6,48 s en médiane pour 24 h, initialisation et écriture comprises, sur une
grille resserrée près des changements de pente. Les stations y sont en
dérivation. La [quinzaine](../science/validation/transient/b13/pointes/campagne/stock/quinzaine.md#ouvrir-les-quatorze-jours-dans-le-navigateur)
montre pourquoi vérifier toutes les clôtures. Le déficit atteint 26,1 t à
J8 puis revient à 247 kg à J9 dans la variante corrigée.

Avec compression sur 582 nœuds, chaque trajectoire de 48 h prend **176 à
187 s** pour l’intégration et l’écriture seules. Le pas est de 150 s.
Aucun chronométrage comparable de SIMONE ne permet de donner un rapport
de vitesse. Les temps de recherche de réglages et de relecture sont distincts.

Pour la [journée de 4 197 nœuds](../science/validation/transient/c05/echelle40/README.md), le calcul modifié
atteint 24 h en 263 s d’intégration. Les pressions passent sous les minima
sur 114 fins de pas, puis au-dessus des plafonds sur 98 des 302 fins de pas.
Le bilan de masse se ferme avec un excédent de stock de 316 tonnes. Ce cas
ne reproduit pas l’état de départ.

![Pressions hors limites et stock du 4 197](../science/validation/transient/c05/echelle40/journee.svg)

![Erreur de pression après arrivée du front sur les dix voies atteintes](../science/validation/transient/e06/detente/thermique40/pressions.svg)

La comparaison ci-dessus porte sur le même essai d’azote pour les deux
modèles représentés. Une seule origine temporelle sert à aligner les courbes. L’erreur
moyenne après arrivée passe de 0,925 à 0,211 bar avec la paroi d’acier.
La voie PT207 se dégrade légèrement. Il reste à vérifier le transfert à
une autre expérience.

[Dossier scientifique](../science/README.md) · [Limites](../science/limitations.md) · [Recettes et lacunes par usage](ecarts-simone.md)
