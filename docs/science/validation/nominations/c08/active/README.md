# C08 actif · capacité et renforcement avec combustible

L’[exemple Rust](../../../../../../back/crates/gazflow-study/examples/c08_active.rs)
compare deux diamètres sur le même trajet entrée, station, conduite,
livraison. La station comporte deux configurations alternatives à
piston. Le [cas passif](../README.md) des deux conduites en parallèle
reste le témoin des chemins indépendants de 3 et 5 kg/s. Ici, la
redondance des machines ne protège ni la conduite commune, ni l’entrée,
ni l’ensemble de la station.

Les [critères et contre-exemples](criteria.md) et la [référence
analytique](reference.py) ont été établis avant le premier rejeu. Ils
fixent les conditions thermodynamiques, les bornes, le domaine des
commandes, la grille explorée, les coûts et les décisions attendues.

## Calcul

1. Pour chaque diamètre, établir le catalogue des indisponibilités avec
   `nova::contingency::catalogue`. Repartir du réseau initial pour chaque
   appel à `contingency::prepare`. La perte d’un piston élimine
   physiquement la machine et sa configuration. Le choix de l’autre
   piston reste permis. Une coupure de station ou de conduite retire la
   liaison. Une perte d’entrée annule son débit disponible.
2. Sur une copie de la topologie restante, projeter la station sur une
   liaison libre et appeler `nova::reinforcement::pipe_capacity`. Seule
   cette copie ignore la consommation et les pressions. Toute livraison
   réalisable sur ce trajet unique utilise au moins autant de masse à
   l’entrée. La source conserve donc son rôle de borne supérieure pour
   le débit utile. Une coupe nulle ferme le calcul sans créer de point
   stationnaire fictif. Cette justification est propre à ce témoin.
3. Sur le réseau actif, appliquer les commandes de [C07](../../c07/README.md)
   avec `search_fixed_choices`, sans adaptateur de classement et sans
   IPOPT. Aux neuf débits explorés, parcourir toutes les configurations
   restantes. Le vérificateur de nomination autorise seulement le
   dépassement de nomination couvert par le combustible. La borne
   physique du nœud reste active. L’essai strict à 6 kg/s supprime cette
   autorisation.
4. Pour chaque tentative, y compris les refus, relancer le calcul
   stationnaire puis `verify_with_fuel` avec la même commande. Conserver
   le mode, la vitesse, le débit brut, le combustible, la livraison et
   les marges violées. Une erreur de simulation ou un désaccord entre
   les deux rejeux interrompent l’export. Le [contrôle Python](verify.py)
   distingue une pression insuffisante, une source saturée et un
   dépassement de nomination. Une convergence des deux appels au même
   moteur ne constitue pas un contrôle indépendant de la physique.
   Celui-ci vient de l’équation de conduite et du bilan analytique.
5. Pour chaque cas, séparer la plus haute livraison vérifiée sur grille
   de la coupe. En déduire les deux bornes de service de C08 et la marge
   à la demande majorée de 10 %. Une absence de rejeu laisse la marge
   vérifiée absente. La grille contient les deux cibles avec réserve
   et les deux demandes sans réserve. Le coût concerne uniquement le
   service nominal sans réserve. Aucun prix de défaillance n’est imputé.

Le calcul réemploie le résultat de la géométrie initiale aux horizons
et dans les variantes où celle-ci reste en service. Les 55 études
distinctes, dont la contre-épreuve stricte, représentent 74 commandes
de machine. L’export brut inclut les identifiants de problème C07, les
décisions, les refus et les prix. Le réducteur vérifie les empreintes des
critères et de la référence, les 74 commandes, la grille exhaustive du
témoin, les deux calendriers de service et l’actualisation. Il publie
l’empreinte de l’export et l’écart maximal de pression de livraison.

## Reproduction

Depuis la racine du dépôt, exécuter les contrôles légers avant le
calcul. Python 3.10 ou supérieur, bibliothèque standard uniquement.

```bash
D=docs/science/validation/nominations/c08/active
python3 -B "$D/reference.py"
python3 -B -m unittest discover -s "$D" -v
```

Dans le conteneur backend limité, depuis `/app/back`, avec un dossier
de sortie vide monté en écriture et sans corpus externe, exécuter

```bash
cargo test --release --locked -p gazflow-study --example c08_active -- --test-threads=1
cargo run --release --locked -p gazflow-study --example c08_active > /out/c08-active.json
```

Depuis la racine du dépôt avec accès au dossier de sortie, contrôler
les valeurs publiées sans relancer le modèle.

```bash
python3 -B "$D/verify.py" /out/c08-active.json > /out/summary.json
```

## Limites

L’exemple est synthétique et stationnaire. Il ne modifie pas le service
passif et ne constitue pas une généralisation à des stations en réseau
maillé. Les consignes et les courbes constantes de consommation sont
imposées. Les pertes de charge suivent le régime rugueux sans pente.
Une capacité observée sur grille n’est pas un optimum continu. La
pression théorique limite de 6,5474686243 kg/s s’applique uniquement à
la première machine sur la conduite initiale. Le pire N-1 inclut toutes
les coupures communes. Les deux blocs de 100 h ne forment ni un coût
annuel ni un cycle d’exploitation. Aucune probabilité d’indisponibilité,
démarche de maintenance, période transitoire, observation de terrain ou
conclusion sur GasLib n’entre dans cette comparaison.
