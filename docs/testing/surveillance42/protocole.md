# Critères avant essai du 21 décembre 2026

Le [témoin initial](../surveillance40.md) reste inchangé. Deux essais distincts
mettent en défaut ses hypothèses. Les instants sont simulés en UTC. Les bornes
absolues, la garde de 0,30 kg/s, les deux confirmations et la cadence de 60 s
restent fixes. Aucune commande ne sort du banc.

## Interruption du producteur et du destinataire

Sur les trente minutes avec compteur tiers, fermer le processus après réception
de la minute 11 avant acquittement. Relancer avec le même journal, renvoyer le
message puis l’acquitter. Vérifier 30 reçus uniques dans l’ordre et la date
de première réception, la restitution du préfixe exact, l’expiration d’une
proposition en attente depuis plus de 60 s, le refus d’une archive différente,
d’une troncature et d’une pièce altérée. Une transaction interrompue ne doit
laisser aucun résultat partiel. Le processus de reprise ne doit pas résoudre de
nouveau les cycles déjà enregistrés. La première réception et son acquittement
doivent pouvoir être enregistrés séparément.

## Diversité des instruments

Sur le [contre-exemple des vingt minutes](../surveillance40.md), les trois
compteurs terminaux restent incapables de distinguer deux causes. Ajouter un
volume tampon tiers, dont le stock est mesuré aux deux extrémités de chaque
intervalle, et le débit moyen consommé à sa sortie. Supposer des erreurs
bornées par 0,5 kg et 0,025 kg/s respectivement. Tester les variations de stock
dans les deux sens. Aucun label, aucune estimation future ni substitution de
débit instantané. Viser deux pertes sur deux détectées au second intervalle,
zéro minute de fausse alarme et une abstention si le bilan tiers contredit les
compteurs. Retirer un stock, retarder une mesure au-delà de 5 s et injecter
un biais qui touche aussi le nouveau bilan pour montrer les limites restantes.

Sur les trente minutes avec panne, vérifier aussi deux voies redondantes de
stock. Comparer les pertes détectées, les ambiguïtés et les abstentions à
l’option avec compteur tiers. Distinguer une information supplémentaire d’une
amélioration du calcul. Les résultats constituent des essais de conception.
