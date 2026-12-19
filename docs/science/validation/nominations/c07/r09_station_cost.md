# R09, choisir un entraînement à service stationnaire égal

## Critères et références avant exécution

Le cas de base est le [témoin C06](../c06/cas-r09.json) inchangé.
Son SHA-256 vaut `d4600137c1148a417739d0904ff824deffd7d17510ed5950ec95519edb99fcfe`.
La demande est de 40 kg/s au nœud c. Le point d’entrée a impose 3 MPa
absolus et la station vise 4,2 MPa au nœud b. La conduite horizontale
de b à c mesure 10 km et 0,5 m de diamètre. Les deux configurations de
compression emploient le même piston de rendement 0,8. Les limites de
rejeu C07 restent 10⁻⁸ kg/s et 0,01 Pa, avec un seuil relatif de 10⁻⁶
entre point et rejeu. Les 60 kg/s du classement linéaire ne constituent
pas une enveloppe hydraulique.

Le test [gazflow-study](../../../../../back/crates/gazflow-study/examples/r09_station_cost.rs)
reprend le constructeur C07. Il confronte la recherche exhaustive
`search_fixed_choices` à un second parcours explicite des alternatives
disponibles. Le second parcours utilise le même noyau stationnaire et
le vérificateur de nomination. Il donne accès aux points non retenus
et aux bornes refusées. L’[arbitre Python](station_cost.py), indépendant
de Rust et sans solveur externe, énumère le fichier C06 et calcule les
attendus suivants. Les deux passages hydrauliques utilisent chacun
13 configurations au total. Aucun poids de classement n’entre dans les
coûts contrôlés.

### Cinq cas d’origine

Avec deux entraînements électriques parfaits et des tarifs variables
nuls, les deux charges fixes fictives valent 12 et 15 unités horaires.
Les deux points du nominal doivent être vérifiés. Le coût minimal est 12.
Sans la première machine, le coût doit être 15. Avec un minimum terminal
à 4,3 MPa, les deux points sont refusés. Sans machine, le domaine est
vide. Si le premier entraînement est plafonné à 1 MW, son point saturé
doit manquer de pression à la livraison et le secours à 15 doit gagner.

La référence utilise du méthane idéal à 288 K, cp = 2 200 J/(kg K) et
R = 8,31446261815324 / 0,01604246 J/(kg K). Avec r = 4,2/3 le travail
isentropique est cp T (r^(R/cp) − 1). La puissance à l’arbre vaut donc
2 613 371,463 W. En saturation on inverse cette formule à 1 MW, ce
qui donne 3 423 048,743 Pa en sortie de station.

Pour chaque pression de départ b, le lecteur résout par dichotomie la
perte de charge de Darcy sur la conduite lisse. Pour une pression c
d’essai, la pression moyenne vaut 2 (b² + bc + c²) / (3 (b + c)).
La masse volumique moyenne suit le gaz idéal. La viscosité suit Lee,
Gonzalez et Eakin. La loi de Colebrook est résolue par point fixe
en 1/√λ. La chute b² − c² vaut λ (L/D) (40/A)² RT pour A la section.
La pression c attendue est 4 076 138,065 Pa, ou 3 270 249,412 Pa sous
le plafond de 1 MW. Les déficits attendus sont 223 861,935 Pa pour
le minimum relevé et 629 750,588 Pa pour le point plafonné.

### Trois décisions supplémentaires sur un témoin dérivé

La commande et le réseau de base sont rechargés séparément. La machine
nommée `economique` reçoit un entraînement au gaz de même plafond
mécanique, d’entrée chimique égale à deux fois la puissance d’arbre.
Le PCI imposé est de 50 MJ/kg. Le prélèvement à l’aspiration vaut
0,104534858529 kg/s. Livrer 40 kg/s impose donc 40,104534858529 kg/s
à la source. Seule la convention explicite `anchor_covers_fuel` autorise
ce dépassement dans la composante de la source. Le secours reste électrique,
au rendement unitaire et au prix fictif de 0,05 unité par kWh.

| Cas dérivé | Tarif gaz par kWh PCI | Coût horaire gaz | Coût horaire électrique | Choix attendu |
| --- | ---: | ---: | ---: | --- |
| Source couvrant le combustible | 0,02 | 116,534859 | 145,668573 | Gaz |
| Source couvrant le combustible | 0,03 | 168,802288 | 145,668573 | Électricité |
| Source fixée à 40 kg/s | 0,02 | Refus de la borne d’injection | 145,668573 | Électricité |

Les charges fixes restent respectivement 12 et 15. Le seuil de bascule
du tarif gaz vaut (3 + 0,05 P) / (2 P) = 0,0255739712 pour P en kW.
Comparer les deux prix seulement si les deux points assurent le service.
Un candidat rejeté ne reçoit aucun coût admissible. L’arbitre exige
tous les choix, leurs identifiants, les signes des flux et les motifs
des rejets. Il contrôle les puissances et les coûts à 10⁻⁸ en relatif,
sans abaisser les exigences de pression et de débit C07. Tout choix non
examiné, point indéterminé ou permutation de scénario interdit un verdict.

## Exécution et lecture du choix

Depuis la racine du dépôt avec l’image de développement existante et le
[pilote CPU](../../../../testing/cpu-budget.md), conserver les deux JSON hors
du dépôt. L’exemple ne demande ni IPOPT ni adaptateur de classement. Le
lecteur et ses [contre-tests](test_station_cost.py) utilisent la bibliothèque
standard de Python 3.

```sh
set -eu
out="$(mktemp -d)"
c07=docs/science/validation/nominations/c07
python3 -B -m unittest discover -s "$c07" -p test_station_cost.py -v
python3 -B scripts/cpu/budget.py -- cargo run --release --locked --offline \
  -p gazflow-study --no-default-features --example r09_station_cost > "$out/r09-cost.json"
python3 -B "$c07/station_cost.py" "$out/r09-cost.json" > "$out/r09-audit.json"
R09_COST_REPORT="$out/r09-cost.json" python3 -B -m unittest discover -s "$c07" -p test_station_cost.py -v
cat "$out/r09-audit.json"
```

Dans `decisions`, lire d’abord `supply_kg_s`, `delivery_kg_s` et
`delivery_margin_pa` de chaque alternative. Une marge de pression positive
ne suffit pas si `refused` signale un dépassement de l’injection. Sur les
points vérifiés, `cost_per_hour` comprend déjà `variable_per_hour`.
`best` identifie le moins cher. S’il est nul, distinguer la liste vide
des machines indisponibles des refus chiffrés sur des commandes essayées.

Le lecteur vérifie l’empreinte des octets de l’entrée C06 et produit celle
du rapport brut. Il conserve les huit empreintes de problèmes calculées
par Rust, vérifie leur format et leur unicité. Il ne reconstitue pas la
sérialisation interne du moteur. Pour contrôler un rejeu, comparer aussi
les empreintes et les décisions aux fichiers conservés de la première
exécution. Les tests de mutation emploient des points synthétiques
au premier appel puis les sorties du moteur au second. Le second contrôle
lit et valide le rapport original avant de trier les machines par identifiant
pour cibler les mutations. Les 76 premières lignes de cette
note forment le protocole préalable, de SHA-256
`7000271c199c2436837258a1c3b546d20adf55f30b5308d20ac2168c9dc347a2`.

## Portée de la décision

- Le [témoin C06](../c06/README.md) et les [résultats C07](README.md)
  distinguent le minimum exhaustif de 12 du premier point de secours à
  15 que donne un budget natif limité à un rejeu. Le classement mixte
  peut changer l’ordre. Le présent contrôle compare toutes les machines
  disponibles, à consignes fixes. Il ne minimise pas les consignes continues.
- Les nominations publiques documentées dans C07 ont leurs propres
  hypothèses. Les points vérifiés de GasLib-11 en journée et en pointe
  consomment respectivement 0 et 0,4361111111 kg/s de combustible, celui
  de GasLib-40 en consomme 0. Elles ne fournissent pas les tarifs fictifs
  de ce banc.
- Sur [GasLib-582](README.md#point-vérifié-sur-gaslib-582), `cold_3104`
  permet un point vérifié à commandes fixes, cinq stations arrêtées,
  `dG_1=d1` et `dG_2=d1_3`. Parmi 76 combinaisons, 12 échouent au bilan de
  composante et 55 au filtre de capacité. Huit n’ont pas été calculées
  hydrauliquement. Le [contrôle XML](check-582.py) porte sur les bilans et
  les bornes. Aucun coût optimal ni borne économique n’en découle.
  Les recherches C07 sur `mild_618`, `cold_13` et `warm_95_2051` restent
  sans point vérifié. Elles ne prouvent pas l’impossibilité générale.
- L’[allocation C09](../../transient/c09/README.md) valorise les livraisons
  et le stock sur une trajectoire. Les charges horaires de cette comparaison
  stationnaire ne s’y substituent pas. Aucune mesure de site n’intervient.

## Résultat du premier passage

L’exécution en profil `release` sans fonctionnalités par défaut et la lecture
indépendante ont satisfait le protocole. Les huit cas totalisent, dans
chacun des deux parcours, 13 couples cas-machine, 9 vérifications et
4 refus. Le cas vide ne déclenche aucun rejeu. Les 26 mutations du lecteur
sont refusées sur les points synthétiques et sur les sorties du moteur.

Le nominal retrouve 12 et l’indisponibilité 15. Les exigences à 4,3 MPa
écartent les deux machines avec un déficit de 223 861,935 Pa. Le plafond
de 1 MW écarte la première avec un déficit de 629 750,588 Pa.
Les points admissibles livrent tous 40 kg/s à 4 076 138,065 Pa absolus.

Au tarif gaz de 0,02, l’entraînement au gaz coûte 116,534859 contre
145,668573 unités horaires pour le secours électrique. À 0,03, le gaz
coûte 168,802288 et le secours l’emporte. Avec injection fixe, la marge
terminale reste positive de 176 138,065 Pa. Le dépassement de la nomination
d’entrée de 0,104534858529 kg/s exclut pourtant le point au gaz même
au tarif inférieur. Le secours électrique assure encore le service.

Empreintes SHA-256 du premier passage, fichiers conservés hors du dépôt.

```text
2a92b68996f9d78ab6792fa710f03b1955019aab645d4484c48acdd6781db4b8  r09-cost.json
83561b1a3a9c6894c3c07b6c5b14e7101f055aff8ae85b10bae713d5c456c0cb  r09-audit.json
```
