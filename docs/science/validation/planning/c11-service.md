# C11 · Service massique par client et par créneau

**Revue du 26 décembre 2026.** Le cas à deux erreurs initiales opposées
est vérifié en stockage isotherme et en [relaxation thermique](../../model/02-pipe.md#stockage-à-relaxation-thermique).
Les autres cas de cette fiche utilisent la relaxation.

Le [rejeu des plans](c11.md) impose des nominations de débit massique
constantes sur chaque créneau. Le contrôle aux extrémités des pas et le
bilan global ne permettent pas toujours de connaître la masse reçue par
un client. Le [contrôle de service](../../../../back/crates/gazflow-study/src/planning/service.rs)
mesure maintenant les masses par sortie nommée selon les flux de chaque
étage retenu par le solveur.

## Deux erreurs initiales opposées

Le [test](../../../../back/crates/gazflow-study/tests/planning_service.rs)
utilise deux conduites de 1 km et de 0,5 m de diamètre, une source à
2,1 kg/s, deux clients x et y à 1 kg/s, deux créneaux de 60 s et un
gaz parfait à 300 K. La pression initiale est de 5 MPa absolus. La
seconde conduite est orientée de y vers la source et présente un débit
négatif. Les profils fournis à l’instant zéro donnent 0,99 kg/s à x
et 1,01 kg/s à y. Les débits aux instants de fin de pas peuvent respecter
exactement les deux nominations.

L’ancien calcul utilisait le flux initial avec un poids de 1/(2√2) au
premier pas TR-BDF2 de 10 s. Il donnait donc au premier créneau
60 − 0,01 × 10/(2√2) kg pour x et 60 + 0,01 × 10/(2√2) kg pour y.
Les écarts de 35,355 g se compensaient dans le bilan global.

Le [contrôle de départ](../../model/ruptures57.md) détecte maintenant
les écarts de chaque frontière avant intégration. La reprise en Euler
applique les deux débits commandés dès le départ. On exige **60 kg pour
chaque client et chaque minute**, 120 kg par client sur la durée totale
et 0 € d'écart entre les deux plans identiques. Les deux lois donnent
ce résultat dans les tolérances.

Le [test négatif du registre de livraison](../../../../back/crates/gazflow-study/src/planning/service.rs)
injecte séparément les anciens écarts de 35,355 g sur le premier des
six pas, dans les deux sens. La somme de 120 kg au premier créneau
reste exacte. Le registre signale dans les deux cas l'échec de livraison
individuelle, ce qui empêche la comparaison économique.
Le seuil massique de 10⁻⁶ kg de C11 s’applique séparément
à chaque client et à chaque créneau. Le seuil de débit en fin de pas
reste 10⁻⁸ kg/s et le rapprochement du calendrier et du stock garde son
plafond de 1 kg.

Le témoin favorable part à 1 kg/s par client puis passe à 0,75 et
1,25 kg/s après la première minute. Les deux plans identiques doivent
donner 60 et 60 kg, puis 45 et 75 kg, et une différence de prix nulle.
Un autre essai intercale une liaison sans profil de débit initial à la
sortie x. Une masse de x ne peut alors pas être attribuée avec ce
contrôle. Le résultat hydraulique reste exploitable, sans montant
comparatif.

## Mesure et décision

Le [noyau](../../../../back/crates/gazflow-core/src/transient/study.rs)
mesure un soutirage positif. Le pas d’Euler implicite utilise le dernier
débit nodal calculé multiplié par la durée. Pour TR-BDF2, les coefficients
de [quadrature massique](../../../../back/crates/gazflow-core/src/transient/integrator.rs)
pondèrent le débit initial issu des extrémités orientées des conduites,
le débit au premier étage et le débit à la fin du pas. Les deux derniers
proviennent de l’injection nette calculée, changée de signe. Le premier terme utilise les
profils orientés des conduites et les dérivations vérifiées. Le
[test de dérivation](../../../../back/crates/gazflow-core/tests/transient_exit_bypass.rs)
contrôle les deux sens du débit, les deux demi-pas, le redémarrage
et le refus de compléter une origine manquante par la demande.
L’état et son rapport doivent s’accorder sur le mode de station, les
débits aux deux ports et l’absence de combustible. Pour l’état initial,
la comparaison reproduit la conversion du débit en unités du solveur
puis son retour en kg/s. Aucun seuil d’accord supplémentaire ne s’applique.

Un organe sans historique vérifiable ou susceptible de prélever du
combustible à l’extérieur rend la mesure inconnue aux clients concernés.
Cette réserve s’applique aux pas TR-BDF2. L’observation d’Euler utilise
directement le débit nodal final.

Lorsque le contrôleur adaptatif retient deux demi-pas, le
[contrôleur](../../../../back/crates/gazflow-core/src/transient/step_control.rs)
additionne leurs deux masses uniquement si toutes deux sont connues.
Le calcul d’essai sur le pas entier et les pas rejetés ne sont jamais
comptés dans les livraisons. Le coût de l’électricité et la consommation
de combustible gardent leur intégration antérieure aux pas acceptés.

| Situation | Résultat dans le rapport C11 |
|---|---|
| Un écart absolu mesuré dépasse `mass_balance_kg` sur un créneau pour un client | Candidat rejeté et motif dans `reason`, même si les écarts se compensent |
| Preuve manquante sur un créneau | `measured_kg` absent au sens JSON `null`, explication dans `service_unavailable`, sans rejet hydraulique sur ce seul motif |
| Thermique ou suivi de composition | Le bilan massique ne qualifie pas le service énergétique et la qualité. Montant comparatif indisponible |
| Aucun candidat vérifié pour une recherche | `comparison` vaut `null`. Les motifs individuels et la couverture de recherche restent disponibles |
| Écart entre deux masses mesurées supérieur à `mass_balance_kg`, historique incomplet ou modifié, stock terminal guidé inférieur | `savings_eur` vaut `null` avec `non_comparable_reason` |
| Deux témoins valides et comparables | Dépense du plan de référence moins dépense du plan guidé |

Les lignes de `deliveries` donnent le client, le début et la fin en
secondes ainsi que les masses nominale et hydraulique en kg. Elles
concernent les créneaux terminés, y compris dans un essai interrompu.
Le champ historique `delivered_kg` conserve le cumul nominal seulement
après les contrôles nodaux et massiques. La comparaison entre deux
candidats porte aussi sur leurs masses respectives. Deux écarts opposés
de 0,75 × 10⁻⁶ kg peuvent respecter chacun leur nomination et pourtant
différer de 1,5 × 10⁻⁶ kg. Le test unitaire correspondant conserve
simultanément les totaux de chaque client et de chaque période.

Les deux ordres de recherche continuent à retenir le candidat vérifié
le moins cher parmi les essais effectués. Aucune autre proposition
n’est rejouée pour fabriquer une comparaison lorsque ces deux candidats
ne sont pas comparables. Le contrôle du passé demeure limité aux
décisions gelées du calendrier commun et à l’empreinte des états acceptés
jusqu’à la coupure. Le contrôle du stock est global. Il ne garantit
pas une pression finale identique à chaque nœud ou une valeur résiduelle
identique par origine du gaz.

## Portée et ressources

La collecte est activée dans le rejeu C11. Elle est désactivée par
défaut dans `TransientConfig`. Elle ne change ni les résidus, ni les
options du solveur, ni les documents de reprise, ni le contrat HTTP.
Elle ajoute des tableaux associatifs temporaires par sortie, une
lecture des extrémités de conduite et des dérivations vérifiées par pas
TR-BDF2 tenté et un cumul
par client. Le rapport conserve une ligne par client et par créneau
terminé pour chaque candidat. Ce coût supplémentaire n’est pas mesuré
ici. La [reprise C12](c12-prefix.md) garde ces masses en mémoire et les
inclut explicitement dans le contrôle d’intégrité du préfixe version 2.
La taille JSON des échantillons publics ne mesure pas cette mémoire.
Les empreintes des rapports antérieurs et leurs mesures de performances
appartiennent à la version testée à l’époque.

Dans le conteneur backend limité, depuis `/app/back`, exécuter

```bash
cargo test --locked --release -p gazflow-study --lib planning::service -- --test-threads=1
cargo test --locked --release -p gazflow-study --test planning_service --test multi_period_planning -- --test-threads=1 --nocapture
cargo test --locked --release -p gazflow-study --features c12-prefix --test planning_service --test multi_period_planning -- --test-threads=1
```
