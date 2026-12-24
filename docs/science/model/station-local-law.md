# Équations locales de la station pilotée

La loi locale reçoit les pressions absolues des deux ports et le débit
massique d’entrée. La première ligne résiduelle porte la commande de
station. Les autres lignes ferment les lois machine, les répartitions
de charge et, selon l’équipement, le carburant et le recyclage.
Les vitesses, pressions intermédiaires et débits de partage figurent
parmi les inconnues en unités SI. Le solveur normalise les résidus avec
les échelles de chaque grandeur. Les échelles de pression et de débit
proviennent de l’étude. Les références numériques des grandeurs propres
à la station sont 100 kJ/kg pour la hauteur, le produit de cette hauteur
par le débit de référence pour la puissance, 300 K pour la température,
et la vitesse maximale déclarée de chaque machine pour sa vitesse.

En marche, la pression d’aspiration interne est la pression amont
diminuée de la perte d’entrée. La pression de refoulement interne est la
pression aval augmentée de la perte de sortie. Chaque extrémité prend
soit la perte fixe GasLib, soit ζ·ṁ·|ṁ|/(2ρA²) avec la masse volumique
au port réseau, prise à la température d’aspiration, y compris au
refoulement (perte dynamique sous-estimée d’environ 10 %, voir
[limitations](../limitations.md)). Les résistances terminales appartiennent au chemin de
compression. Le by-pass d’une station native est un clapet sans perte
propre avec 0 ≤ ṁ ⟂ p_aval − p_amont ≥ 0. À débit et différentiel
nuls, le rapport signale le point de contact des deux régions du
clapet. La vanne de by-pass d’une station importée de GasLib impose
p_aval = p_amont. Son débit signé reste déterminé par les bilans
réseau, dans les limites du lien. Une direction CDF choisie
explicitement intersecte ces limites avec ṁ ≥ 0 ou ṁ ≤ 0.
Le rapport conserve le débit issu des bilans, identifie toute borne
violée et enregistre la caractéristique du by-pass et la direction
demandée. La branche de compression active reste en sens direct.
L’arrêt impose le débit nul et libère les deux pressions. Une consigne
de refoulement inférieure à l’aspiration active le by-pass déclaré ou
l’arrêt. Il en va de même d’une pression de refoulement maximale
inférieure à l’aspiration : la limite interdit alors toute compression
et la hauteur demandée serait négative. Le by-pass d’une station native
lamine sans perte et n’est donc jamais un laminage à hauteur négative.
[Schmidt et al., §2.2.1, figures 13 et 14](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=11) ·
[Pfetsch et al., §2.3 et équation (12)](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=6)

## Commande en service : complémentarité avec le débit

Notation : `m` est le débit net livré par la station (débit d’entrée moins le
carburant d’aspiration), `c = min(r₀, …, r_k)` est la plus petite des marges
de commande normalisées (consigne, aspiration minimale, refoulement maximal,
débit d’entrée maximal, vitesse haute, étouffement, puissance disponible).
La ligne de commande en service est la complémentarité
`0 ≤ m ⟂ −c ≥ 0`. Sous forme de résidu, avec la fonction `min` de
`complementarity.rs`, `r = −min(m, −c) = max(c, −m)`. La forme de
Fischer-Burmeister, `r = −φ(m, −c)`, a les mêmes racines. Dès que `c ≥ −m`,
ce qui est le cas de tout point en service, `r = c` : le comportement du
régime en service est celui qui précédait.

| `m` | `c` | Lecture |
|---|---|---|
| `m > 0` | `c = 0` | En service : une marge est nulle et les autres sont positives. Mode compression ou recyclage. Seule racine avec un débit direct. |
| `m > 0` | `c > 0` | Pas une racine. Aucune limite n’est atteinte alors que la station pourrait encore agir. |
| `m > 0` | `c < 0` | Pas une racine. Un point qui viole une limite n’est plus une solution. |
| `m = 0` | `c ≤ 0` | Fermée par la loi. Aucune marge ne peut s’annuler à débit positif. Mode arrêtée, équation active égale à la marge la plus négative. |
| `m = 0` | `c > 0` | Pas une racine. La consigne peut être servie : la station ne se ferme pas. |
| `m < 0` | quelconque | Pas une racine. Le clapet de la machine interdit tout débit inverse. |

### Marche et arrêt par rampe : fraction `ramp_fraction`

Le champ optionnel `ramp_fraction = w ∈ [0, 1]` de la commande en service module
la seule marge de consigne `r₀` (`setpoint_margin`), pas les limites. Avec `p₁`
et `p₂` les pressions aux ports et `m` le débit d'entrée :

| Consigne | Marge à `w` |
|---|---|
| pression aval `p*` | `p₁ + w(p* − p₁) − p₂` |
| rapport `ρ*` | `(1 + w(ρ* − 1))·p₁ − p₂` |
| pression amont `p*` | `p₁ − (p₂ + w(p* − p₂))` |
| débit d'entrée `q*` | `w·q* − m` |
| vitesse | refusée si `w` est déclaré (aucune carte à vitesse nulle) |

Absent et `w = 1` retrouvent les marges sans fraction au bit près (le code garde
les expressions d'origine). Valeur déclarée hors de `[0, 1]`, ou non finie :
refus nommé `ramp_fraction`. À `w = 0` la cible n'a plus de hauteur : pour les
trois consignes de pression, avec `p₂ > p₁` la marge `p₁ − p₂` est négative et la
complémentarité ferme la station à débit nul, sans singularité. Avec `p₂ = p₁`
exactement, la marge est nulle : le point est une frontière de la règle de
fermeture (marge strictement négative requise), qu'aucune garantie ne tranche. Pour la consigne de
débit, `w = 0` impose `m = 0` en service, sans fermeture par la loi. Le calendrier
transitoire interpole `w` (absent vaut un) ; voir la fiche des
[organes pilotés](10-organes-pilotes.md), section 5.3, cas C8, test `station_ramp.rs`.

Fermeture : la région fermée est celle où une marge de port (consigne de
pression ou de rapport, aspiration minimale, refoulement maximal, débit
d’entrée maximal) vérifie `r < −m`. Les inconnues internes (vitesses,
pressions intermédiaires, partages, carburant, recyclage) n’ont alors aucun
sens physique : elles sont ramenées à leur valeur de départ, aucune machine
ni aucun entraînement n’est évalué, et la puissance, le carburant et le
recyclage sont nuls. Une limite de machine (vitesse, étouffement, puissance)
ne ferme jamais la station : à débit nul ces marges sont positives, et à débit
positif la limite atteinte fixe le point de fonctionnement.

Cas d’illustration, avec `a` fixé à 30 bar et la station orientée de `a` vers `b`.

| Situation | Racine | Observation |
|---|---|---|
| Consigne de refoulement 40 bar, conduite `b`–`c`, `c` fixé à 50 bar | `m = 0`, `p_b = 50 bar` | `r₀ = −10 bar`. Fermée, limite nommée : consigne. Aucun débit inverse. |
| Aspiration imposée à 25 bar, aspiration minimale 30 bar | `m = 0` | Marge d’aspiration constante négative. Fermée, limite nommée : aspiration minimale. |
| Consigne de refoulement 40 bar, `c` fixé à 35 bar | `m > 0`, `p_b = 40 bar` | En service, `c = 0`. Comportement inchangé. |

Une station fermée ne produit aucune erreur de paramètre : le compresseur à
piston à débit nul a une vitesse nulle, et la puissance maximale d’un
entraînement n’est évaluée que pour une puissance d’arbre positive. Dans le domaine du NLP (sans fermeture), la marge de puissance maximale d’un entraînement arrêté vaut `−P` (nulle à puissance nulle) au lieu d’être absente : le nombre de lignes de la station est le même à chaque itéré, ce que le bloc creux du NLP exige.

Hauteur négative. Une station ne lamine jamais, par un moteur ni par une
machine à hauteur négative. Quand la cible de refoulement (consigne ou limite
maximale) est inférieure à la pression d’aspiration, la station prend le
by-pass déclaré, sinon elle se ferme. Quand la hauteur dépend du point de
réseau seul (consigne d’aspiration, de débit ou de vitesse), le signe de la
hauteur n’est pas une propriété locale de la loi : le rapport reste
alors hors enveloppe avec la limite de hauteur nommée, et ce point ne peut pas
servir de témoin de faisabilité. [Plan §4.4 et §4.5](../../plans/plan-noyau-v2.md)

Chaque turbo lie sa vitesse et son débit d’aspiration à la hauteur
isentropique calculée par la même EOS que la masse volumique. Le piston
lie le débit à sa cylindrée nominale et à sa vitesse. La commande en
service ferme le minimum des marges normalisées de consigne et de
limites hautes. Les marges couvrent la pression d’aspiration minimale,
le refoulement maximal, le débit d’entrée maximal déclaré, la vitesse
haute, l’étouffement, la puissance disponible et les limites de couple
ou de taux du piston quand elles sont déclarées. Une limite atteinte
peut laisser une marge de consigne positive. Le rapport donne les
marges en SI, leurs échelles, la première équation active et toutes
les limites simultanément atteintes. [Fiche des turbocompresseurs](turbo-gaslib.md) ·
[Fiche thermodynamique](04-stations.md)

En parallèle, les unités partagent les mêmes pressions d’aspiration
et de refoulement. Le débit du dernier membre ferme le bilan de
l’étage. Les machines d’un même arbre partagent la vitesse. Les unités
identiques en parallèle sur cet arbre partagent également le débit.
Avec plusieurs arbres libres, les unités identiques et libres d’un même
étage partagent également le débit. Les autres montages exigent des
vitesses individuelles déclarées pour fixer leur répartition de charge.
Les vitesses nominales du catalogue servent de graines. Les étages se
succèdent selon leurs numéros et transportent la température issue
du bilan d’enthalpie de l’étage précédent. Le refroidisseur déclaré
peut plafonner la température après le dernier étage.
[Schmidt et al., §2.2.2](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=14)

La puissance d’arbre est sommée par entraînement. Le prélèvement gaz
se fait une seule fois après le calcul de l’énergie de l’entraînement,
sur PCI massique déclaré ou calculé pour la composition de l’étude.
Un prélèvement avant la compression réduit le débit machine frais
et le débit aval net. Un prélèvement sur un autre nœud laisse le
débit net de la station égal à son débit d’entrée et ajoute une
consommation sur ce nœud. Le rapport publie les deux débits ports
et le débit combustible.

Si un recyclage est déclaré, son débit est complémentaire à la plus
petite marge de vitesse basse ou de pompage. Il augmente le débit
interne machine tout en laissant inchangés les débits nets des ports.
Le mélange d’aspiration conserve l’enthalpie du gaz frais et du gaz
de retour, ramené à la pression d’aspiration par détente isenthalpique.
L’inconnue de température du mélange ferme ce bilan. Sans recyclage,
une limite basse franchie donne le statut hors enveloppe et nomme
la marge physique. Les régimes de cylindrée réduite du piston et les
couples maximaux absents restent signalés par des diagnostics.

Dans les essais locaux, le piston à 8 kg/s aspire à 30 bar absolus.
Un rapport de température isentropique de 1,1 donne une hauteur de
52,5 kJ/kg, une température réelle de 337,5 K à η = 0,8 et une puissance
de 525 kW. Une limite de puissance à 525 kW et une aspiration minimale
à 30 bar sont restituées simultanément lorsqu’une consigne aval
plus haute reste hors d’atteinte. Les tests recoupent les deux formes
de complémentarité, les températures d’étages, le partage parallèle,
l’entraînement commun et le recyclage. [Tests locaux](../../../back/crates/gazflow-core/tests/station_law.rs) ·
[Tests réseau](../../../back/crates/gazflow-core/tests/steady_l5c.rs)
