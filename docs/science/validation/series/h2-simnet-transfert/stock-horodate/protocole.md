# R12 · Débit moyen masqué et observations retardées

Le [transfert H₂-SimNet historique](../README.md) conserve son maximum de
1,173 kg/s et son échec au seuil de 0,5 kg/s. Pour une nouvelle évaluation
du même signal, les trois topologies nominales de V2 ont déjà servi à des
expériences. L’en-tête du membre perturbé `down/constant_segment/startdelayC1`
omet toute colonne de temps en version propre et bruitée. Le lien membre,
commande et horloge manque également à la [provenance existante](../../h2-simnet-d02/physique/provenance/README.md).
Seuls les en-têtes ont été consultés. [Publication H₂-SimNet V2](https://zenodo.org/records/17871393)

## Témoin synthétique

La nouvelle trajectoire couvre 144 intervalles de 60 s de deux volumes
rigides et homogènes de 425 et 318 m³, avec un gaz parfait à R = 500 J/(kg K).
Le générateur intègre séparément leurs masses sous trois flux moyens par
intervalle, l’entrée, le transfert interne et la sortie recherchée. Les
profils comprennent des harmoniques et une pointe, avec cinq phases tirées
après gel. Les deux températures changent. Les pressions sont calculées
à partir des masses intégrées. Les mesures d’entrée et d’état ont des
perturbations bornées et reproductibles de ±0,045 kg/s, ±300 Pa et ±0,05 K.
Aucun paramètre de l’estimateur n’est ajusté. Ce cas vérifie un bilan sur
un modèle sans fuite ni branche cachée, avec températures et volumes
connus. Il ne valide ni une mesure de terrain ni le débit instantané de
G3 sur H₂-SimNet. Un soutirage supplémentaire inconnu se confondrait
avec le débit masqué dans ce bilan global.

La projection donne une heure d’événement et une heure de réception.
Le cycle est émis 3 s après la fin de l’intervalle. Le lecteur est
alimenté séquentiellement et ne reçoit ni débit cible, ni débit interne,
ni commande, ni graine. Les pressions et températures courantes et
précédentes identifient les deux stocks totaux à une incertitude bornée.
Le débit moyen masqué égale le débit d’entrée moyen moins la variation du
stock total divisée par 60 s. Les bornes proviennent directement des
incertitudes instrumentales déclarées. Le centre de l’intervalle donne
l’estimation. Le premier cycle amorce l’estimateur. Au rejeu avec défauts,
l’injection du cycle 31 et la pression du second volume au cycle 58 arrivent
après leur échéance. La pression du second volume manque au cycle 80.
Une réception tardive peut fournir un état antérieur à un cycle futur,
sans réviser un résultat déjà émis. Attendre les seuls refus 31, 58, 80
et 81 au second rejeu. Les deux rejeux partagent la même trajectoire.

## Verdict

Le passage nominal doit couvrir les 144 intervalles. Le rejeu avec défauts
doit couvrir les 140 intervalles observables et publier les quatre refus.
Sur les estimations publiées, exiger un écart maximal de 0,5 kg/s et une
couverture d’intervalle d’au moins 90 % sur tous les intervalles et sur
les pointes. Les pointes correspondent au décile haut des valeurs absolues
de référence, dans les deux rapports sans influencer le calcul. Exiger une
MAE inférieure à celle du débit d’entrée pris comme estimation sans
variation de stock, globalement et en pointe, et au maintien causal de
l’estimation du cycle précédent aux dates communes. Publier les effectifs,
les erreurs, la couverture et la largeur maximale, y compris les refus.

Figer protocole, calcul et notation avant de tirer la trajectoire.
La préparation écrit uniquement les données d’entrée. L’estimateur
n’ouvre que ce flux. Après le calcul, sceller les prédictions et le code,
puis noter les deux rejeux en vérifiant les empreintes et en régénérant
la projection et la cible. La séparation procède par processus et par
fichiers sur un même hôte. Elle établit les entrées effectivement utilisées
par le code et l’intégrité du rejeu.
