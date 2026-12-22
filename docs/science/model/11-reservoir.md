# Stockage idéal à volume fixe

Pour tester un délai de réduction du soutirage, voir le [banc avec
conduite et régulation](../validation/transient/regulation49/README.md).
La mesure retardée commande la vanne. Le soutirage suit son propre
calendrier. Atteindre la masse minimale entre deux instants de lecture
suffit à interrompre la livraison sur ce banc.

Le modèle de [réservoir indépendant](../../../back/crates/gazflow-core/src/reservoir.rs) relie une pression absolue à une masse positive. Dans une enceinte rigide contenant un gaz parfait à température uniforme constante, `p = m R T / V`. L’exploitabilité est limitée à l’intervalle de masses fourni par l’utilisateur. Le modèle suppose que l’échange de chaleur nécessaire au maintien de T est possible à tout instant.

Les demandes d’entrée et de sortie, en kg/s et positives ou nulles, restent constantes pendant une phase. Les capacités des deux ports sont interpolées linéairement en fonction du stock. Les débits admis sont les minima des demandes et des capacités. Sur chaque segment de l’enveloppe, on insère les intersections avec la demande pour que les deux débits admis soient affines en masse.

Sur un tel segment, `dm/dt = q_entrée − q_sortie = v₀ + b(m−m₀)`. Pour une durée Δt, l’incrément de masse vaut `v₀ Δt` si b est nul et `v₀ expm1(b Δt) / b` sinon. Les deux transferts bruts sont intégrés à partir de la masse moyenne sur le segment. Lorsque le débit net s’annule avant la prochaine borne, la solution tend vers son équilibre sans le franchir. À la limite basse, le soutirage maximal est limité au débit admis en entrée. À la limite haute, l’injection est limitée au soutirage admis. Une phase suivante peut inverser le mouvement.

À chaque phase, le moteur vérifie que la différence des deux masses transférées décrit la variation de stock. Pour des flux simultanés très grands, les arrondis des transferts peuvent rendre cette différence inexploitable. Au-delà de 64 fois l’epsilon machine multiplié par le plus grand stock aux deux extrémités et par le nombre de points de rupture augmenté de un, le moteur signale une erreur numérique. Cette garde concerne la représentation en double précision.

Les [références analytiques et limites de qualification](../validation/transient/b07-reservoir.md) distinguent le premier contact avec une contrainte du premier manque de livraison. L’intervalle autour du contact représente la résolution de restitution. Il ne couvre ni l’incertitude des capacités ni l’erreur de modèle. Ce calcul ne représente pas les volumes poreux, la détente réelle, la stratification, la thermique d’une enceinte isolée ou la rétroaction du réseau.

## Banc de couplage distinct

Le [banc R05](../validation/transient/r05/README.md) relie ce réservoir à une résistance stationnaire sans volume. La pression du stock pilote le débit de soutirage lorsque la pression aval est imposée. L’exemple demeure extérieur au calcul transitoire général et à la route HTTP autonome.

Le [banc à conduite avec accumulation](../validation/transient/r05/pipe/README.md)
ajoute la conservation du stock réparti. Le débit soutiré au réservoir est
recherché par égalité entre le transfert intégré de B07 et le flux amont
intégré de la conduite à pression commune. Le débit livré à l’aval peut
être différent. Le banc vérifie une solution affine et un mode acoustique
jusqu’au premier contact du réservoir, hors API.
