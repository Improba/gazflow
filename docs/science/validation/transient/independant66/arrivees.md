# Fenêtres déduites des temps de vol

Complément défini après l'échec des fenêtres de 204 pas et avant les
deux essais ci-dessous. Les critères du [protocole](protocole.md)
restent inchangés. Conserver toutes les variantes. Aucune trajectoire
du moteur ne sert à estimer une date d'arrivée ou une célérité.

Les ruptures de pente de la source s'étendent de 2 à 8 s. Les temps
de vol analytiques depuis la source sont 0, 4 et 12 s. À chaque sonde
de retard τ, réserver l'intervalle de 2 + τ à 8 + τ, avec une garde
d'un pas grossier de chaque côté pour couvrir les pas voisins. Les
rampes sont traitées avec le plateau intermédiaire. Conserver
Δx = 12,5 m, Δt maximal = 250 ms et Δt local = 62,5 ms.

* **Arrivées**. Fusionner les intervalles qui se recouvrent. Deux
  fenêtres de 1,75 à 12,25 s et de 13,75 à 20,25 s, soit 288 pas.
* **Propagation**. Inclure également le transit entre les sondes.
  Une fenêtre de 1,75 à 20,25 s, soit 306 pas.

Vérifier toutes les dates et tous les critères de la grille fine sur
chaque variante. Compter les pas et les étages implicites comme mesure
du travail numérique. La durée sur machine et la généralisation des
temps de vol à d'autres lois de stockage restent hors de ce contrôle.
