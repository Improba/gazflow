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
au port réseau. Les résistances terminales appartiennent au chemin de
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
l’arrêt.
[Schmidt et al., §2.2.1, figures 13 et 14](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=11) ·
[Pfetsch et al., §2.3 et équation (12)](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=6)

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
