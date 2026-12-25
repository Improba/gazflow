# C09 Allocation des coûts de transport

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

La règle facultative `source_mass_v1` produit une valorisation analytique en
EUR sur l’horizon transitoire demandé. Elle utilise les quantités transportées
sur les pas acceptés, indépendamment des pas publiés. Le dossier ZIP conserve
les hypothèses et le rejeu compare les mêmes montants sur le calendrier imposé.
Les prix n’entrent pas dans l’empreinte des conditions hydrauliques.

## Règle

Pour tout lot de gaz, la valeur directe est la somme des produits de sa masse
par origine et des prix massiques correspondants. Tout gaz déjà présent à
l’ouverture utilise le prix explicite du stock d’ouverture. Le gaz acheté
pendant l’horizon utilise le prix déclaré de sa source extérieure.

Les sorties sont les livraisons, les retraits déclarés comme pertes et le
combustible consommé par les stations. Le stock de clôture reste un poste de
valorisation à part entière. Les pertes portent sur des retraits modélisés et
suivis individuellement. Les écarts de conservation restent visibles dans les
bilans et ne sont ni facturés ni utilisés pour ajuster un mouvement.

Les charges communes en EUR sont la valeur directe du combustible et des
pertes, l’électricité déclarée en joules convertie en MWh puis multipliée par
son prix, et les charges d’exploitation déclarées pour l’horizon. La règle
divise ce total par la somme des masses livrées et de la masse du stock de
clôture. Chaque livraison et le stock final reçoivent cette charge commune au
prorata de leur masse, en plus de leur valeur directe. Le coût unitaire d’une
livraison s’exprime en EUR/MWh de PCS lorsque son énergie est strictement
positive. La base du PCS est reprise du bilan de qualité présent dans le
rapport. L’électricité et les charges d’exploitation sont des données de
l’étude, à renseigner explicitement même lorsqu’elles sont nulles.

Le service vérifie la couverture des retraits, la fermeture pour chaque
origine et la cohérence du total monétaire. Les calculs flottants n’appliquent
aucun arrondi intermédiaire. Les tolérances absolues sont `1e-8` fois le
maximum de 1 et du montant ou de la masse de référence du contrôle. La marge
temporelle emploie le même facteur. Un horizon interrompu reste non valorisé.

## API v2

À joindre à une requête qui active `delivery_audit` et déclare les points
de retrait couverts, y compris les pertes éventuelles.

```json
{
  "transport_cost": {
    "rule": "source_mass_v1",
    "opening_stock_eur_per_kg": 0.4,
    "purchase_eur_per_kg": {"A": 0.5, "B": 0.75},
    "loss_nodes": ["loss_meter"],
    "electricity_energy_j": 54000000,
    "electricity_eur_per_mwh": 80,
    "operating_cost_eur": 8.6
  }
}
```

La requête est invalide si un prix manque, si un point de perte n’est pas suivi
ou si une quantité ou un prix est négatif. Le résultat facultatif
`transport_cost` paraît dans la réponse batch, les trames terminales WebSocket
et les archives des études concernées. Son état est `allocated` avec le rapport
ou `unavailable` avec une raison typée, par exemple `unclassified_withdrawal`
si l’audit n’attribue pas un retrait à une livraison ou à une perte reconnue,
ou `incomplete_horizon` si la simulation s’arrête avant l’horizon demandé.
Les archives et requêtes sans cette option n’ont pas ce champ.

## Preuves

Le classeur `reference-c09.xlsx`, livré séparément, utilise un bilan synthétique
de 24 h avec deux sources, deux clients, un retrait déclaré comme perte et
une consommation de combustible. Les hypothèses de masses, de prix et d’énergie
sont saisies directement dans la feuille. Les valeurs de référence proviennent
de formules du classeur, recalculées aussi dans LibreOffice Calc. Elles sont
comparées à Rust avec une tolérance absolue de `1e-10` par valeur.

| Mouvement | Stock initial (kg) | Source A (kg) | Source B (kg) | Valorisation directe (€) | Après répartition (€) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stock d’ouverture | 100 | 0 | 0 | 40,00 | |
| Achats | 0 | 120 | 80 | 120,00 | |
| Livraison D1 | 15 | 45 | 20 | 43,50 | 50,292727 |
| Livraison D2 | 25 | 35 | 25 | 46,25 | 53,467273 |
| Combustible | 5 | 8 | 2 | 7,50 | |
| Retrait de perte simulé | 2 | 3 | 5 | 6,05 | |
| Stock de clôture | 53 | 29 | 28 | 56,70 | 66,04 |

Les 300 kg disponibles se répartissent en 275 kg utiles, 15 kg de combustible
et 10 kg de perte. Les 23,35 € de charges communes incluent 1,20 € d’électricité
et 8,60 € d’exploitation. La somme des montants attribués, 169,80 €, égale
la valeur engagée pour le stock initial, les achats, l’électricité et
l’exploitation. Les trois bilans par origine ferment avant valorisation.

Le témoin HTTP traite un réseau simulé au méthane, vérifie les 400 kg livrés,
la valeur directe de 160 €, la charge commune de 1,20 €, et compare le rapport
intégral en publication complète, réduite et au rejeu ZIP. Le test négatif
vérifie la réaction à un point de retrait manquant, un prix absent ou négatif,
un bilan déséquilibré et un horizon interrompu.

```sh
python3 docs/science/validation/transient/c09/lire-reference.py \
  /chemin/reference-c09.xlsx \
  --check docs/science/validation/transient/c09/reference-c09.json
```

Dans le conteneur de développement du dépôt, depuis `back`, exécuter
`cargo test --locked -p gazflow-study --test transport_cost` et
`cargo test --locked -p gazflow-server --test api_v2 gas_delivery_audit_survives_sparse_publication_and_replay`.

Le cas synthétique qualifie la règle d’allocation économique sur des masses
connues. Le témoin HTTP qualifie le raccord aux pas intégrés. Aucun des deux ne
constitue une mesure de terrain. Le coût représente une affectation analytique
en EUR sur un horizon. Les taxes, la facturation réglementaire, les variations
de prix dans le temps, les stocks à prix historique par lot et l’attribution
monétaire des constituants par source restent hors du domaine de la règle.
