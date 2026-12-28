# Piloter une rampe de pression par rejeux externes

Sur [GasLib-4197, nomination 1590](../validation/transient/c05/pilotage60/README.md),
le [pilote de gazflow-study](pilotage59.md) règle la pression de
`source_11` à 24 h. Le simulateur externe conserve les amorces, le transport
par parcelles et les instruments du [banc de relaxation](../validation/transient/c05/fenetre59/README.md).
La commande de 23 h et toutes les commandes de débit restent fixes.
La [reprise du lot 62](../validation/transient/c05/reprise62/README.md)
réutilise le préfixe du témoin pour les sondes et propositions à 75 s.
Elle conserve le transport et les rejets du contrôleur. La confirmation
et la journée à 37,5 s repartent du permanent. L'expérience hydraulique
C12 conserve son propre domaine.

## Calcul partagé avec le pilote multisource

Le paramètre $u$ en Pa désigne la différence entre la pression finale et
la pression de référence de la source. Une fois la pression absolue de
référence connue, le simulateur interpole linéairement entre le point de
23 h et cette consigne finale. Les bornes de $u$ doivent déjà tenir compte
des limites de la source. Pour cet essai, la plage va de la commande
témoin à zéro. Ce choix autorise uniquement un relèvement de la pression
finale par rapport au témoin.

À l'horizon $T$, le simulateur fournit la variation $M(T)-M(0)$.
L'[adaptateur](../../../back/crates/gazflow-study/src/planning/pilotage/external.rs)
en déduit l'écart à la cible

$$
F(u) = [M(T)-M(0)] - [M_\star-M(0)].
$$

La cible $M_\star$ vaut $M(0)$ si `target_stock_kg` est omis. Les deux
pilotes appellent la [même fonction de correction](../../../back/crates/gazflow-study/src/planning/pilotage/correction.rs).
Elle estime la sensibilité par deux sondes à 0,1 % de la plage de
réglage, ou par une sonde et l'état courant à une borne. Ici la première
sonde augmente la pression de 9,61841 Pa environ. La pente provient des
rejeux de cette campagne. Le [réglage historique à 300 s](../validation/transient/c05/stock58/README.md)
utilisait une estimation initiale tirée d'essais antérieurs.

Avec une seule commande et une pente utilisable $g$, la projection du
modèle linéaire revient à ramener $u-F(u)/g$ dans l'intervalle admissible.
Une sonde hors limites bloque le sens concerné. Le pilote accepte une
correction admissible si elle réduit strictement la valeur absolue de
l'écart. Il peut diviser le déplacement par deux jusqu'à huit fois et
réestime la pente à chaque nouvelle itération. Un arrêt sans solution
ne démontre pas l'impossibilité physique du stockage demandé.

## Contrat de rejeu

`Campaign::run` reçoit une fonction de simulation qui transforme une
`Command` en `Observation`. Pour un calcul réparti sur plusieurs processus,
`Campaign::advance` relit l'historique depuis le début et recalcule chaque
décision sans relancer les simulations. L'[exemple stock60](../../../back/crates/gazflow-study/examples/stock60.rs)
lit cette campagne sur l'entrée standard. Pour amorcer une campagne,
dans le conteneur backend sous `/app/back`, utiliser le fichier suivant.

```json
{
  "initial_delta_pa": -9618.40996167123,
  "min_delta_pa": -9618.40996167123,
  "max_delta_pa": 0.0,
  "frozen_until_s": 82800,
  "horizon_s": 86400,
  "max_step_s": 75,
  "fine_step_s": 37.5,
  "stock_tolerance_kg": 0.05,
  "fine_tolerance_kg": 1,
  "balance_tolerance_kg": 1e-7,
  "max_iterations": 4,
  "history": []
}
```

```bash
cargo build --locked --profile validation -p gazflow-study --example stock60
target/validation/examples/stock60 < history.json
```

Le champ `next` indique l'étape, l'écart de pression en Pa et le plafond du
pas demandés. Le [script de campagne](../validation/transient/c05/pilotage60/regler.py)
ajoute à `history` une observation par journée
intégrée depuis l'origine. Les indices de `candidate` et des itérations
terminées commencent à zéro. Le code de sortie 0 couvre une demande de
calcul supplémentaire ou une vérification réussie. Seul `verified: true`
atteste ici les deux grilles. Un refus donne le code 1 et une raison.
Une entrée incohérente ou une erreur de lecture ou d'écriture donne le code 2.

| Étape | Condition de passage |
|---|---|
| `baseline` | Le témoin doit finir à l'horizon avec limites et bilan conformes. |
| `probe` et `proposal` | Même état initial, même préfixe jusqu'au gel inclus et commande demandée. Un dépassement de limite ou de bilan exclut l'essai de la correction. |
| `confirmation` | Après un écart de stock en valeur absolue strictement inférieur à 0,05 kg, un nouveau calcul à 75 s doit reproduire l'observation entière et l'empreinte de trajectoire. |
| `fine` | La même commande à 37,5 s doit conserver l'origine, respecter limites et bilan et donner un écart de stock en valeur absolue strictement inférieur à 1 kg. Le maximum des pas acceptés après gel doit diminuer. |

Le seuil plus serré de réglage ménage une marge avant la vérification à
1 kg. Il ne garantit pas la réussite sur la grille réservée. Cette grille
n'intervient jamais dans la correction. Ses observations temporelles
diffèrent de celles à 75 s, ce qui exclut une comparaison bit à bit
des préfixes entre les deux grilles. En cas de refus, la proposition reste
identifiable dans le rapport.

## Portée de la preuve

Le pilote vérifie l'enchaînement des essais, leurs indicateurs et la
cohérence des empreintes. Le [lecteur des traces](../validation/transient/c05/pilotage60/controle.py)
doit établir ces indicateurs à partir des journées brutes. Il vérifie les entrées, la
géométrie, le modèle, la grille, les arrêts imposés dont le gel, les
consignes et les limites observées. Le champ `limits_ok` rend compte des
contrôles du banc. Le champ `max_balance_error_kg` doit couvrir le maximum
absolu des défauts par pas, des cumuls du moteur et du bilan recalculé
sur chaque pas à partir du stock et du flux net cumulé. Son plafond reste
à 10⁻⁷ kg. Les empreintes de trajectoire excluent les mesures de temps de
calcul et de mémoire. Un historique isolé ne permet pas de vérifier les
données brutes ni d'établir à lui seul qu'une confirmation a été recalculée.

Les [tests unitaires](../../../back/crates/gazflow-study/src/planning/pilotage/external/tests.rs)
imposent une réponse analytique de pente 2,5 kg/Pa avec un zéro à
−923,75 Pa et un décalage de 0,25 kg sur la grille fine. Ils vérifient
la recherche, la reprise de l'historique et les refus. La campagne
hydraulique sur GasLib constitue une comparaison de simulations à deux
pas sur un seul scénario. Il manque des mesures synchronisées de terrain
pour quantifier l'erreur physique de restitution.
