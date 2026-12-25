# C05 · Réserve partagée après le refus à 256

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Le [journal à 256 parcelles par conduite](../README.md#refus-à-256-parcelles-du-17-décembre-2026)
montre que la contrainte locale est saturée avec seulement 8 635 parcelles
réparties sur 3 537 conduites, soit 2,44 en moyenne. L’essai ci-dessous
cherche à franchir ce point avec une réserve limitée. Il conserve les
témoins brut et réduit, le moteur, le gaz global, le calendrier, le
maillage, les tolérances, la règle de fusion et la rétention horaire.

Le [protocole](protocol.json) porte l’empreinte SHA-256
`41f962378c741a5b6a2fc7f5e310e5c7f9e001b8d1aa12241a818824d9c4a2b7`,
fixée avant cet essai. Le [nouveau test](../../../../../../back/crates/gazflow-io/tests/transient_day_4197_reserve.rs)
a sa propre cible Cargo. Les trois plafonds ont des portées distinctes.

1. Le moteur autorise au plus **384 parcelles par conduite**, y compris
   pendant les sous-pas de transport. Les classes de fusion restent
   ancrées à zéro et de largeur 0,01. Le même contrôle d’admissibilité
   s’applique à chaque entrée. Une insertion impossible échoue sans
   tronquer la file ni imposer une moyenne de classes différentes.
2. À chaque état accepté, le banc additionne les dépassements positifs
   de 256 sur toutes les conduites. Le budget partagé est de **128**,
   soit une demi-file historique supplémentaire pour le réseau. Par
   exemple, 300 et 340 occupent à elles deux toute la réserve. Le couple
   384 et 257 est refusé. L’histogramme et les identifiants des conduites
   utilisatrices sont publiés avant le contrôle.
3. Le banc refuse aussi un état accepté dépassant **10 611** parcelles,
   soit trois par conduite en moyenne. Cette borne laisse une marge
   d’environ 23 % par rapport au dernier inventaire à 256. Elle s’applique
   même si aucune conduite n’utilise la réserve.

Les deux critères agrégés portent sur les échantillons acceptés. Une
allocation provisoire lors d’un sous-pas et les copies des états retenus
restent hors de leur périmètre. La borne locale reste applicable au cours
du transport. Le pic mémoire du processus et celui du conteneur sont
mesurés séparément. Cette expérience ne modifie aucun comportement par
défaut et ne garantit pas la couverture d’un horizon plus long.

## Contrôle

Le [lecteur Python](audit_reserve.py) vérifie les empreintes des XML, de
la politique et des observations de référence. Sur les 324 pas allant
jusqu’à 81 225 s, il exige l’égalité exacte de tous les champs comparables
au témoin à 256 hors temps d’exécution et mémoire. Le journal de référence
inclut notamment le stock, les résidus, le nombre de parcelles, les
extrema de pression et l’empreinte des couples nœud et sens de dépassement.
L’identité de ces observations n’établit pas l’égalité des champs complets.
L’empreinte normalisée permet de réutiliser un témoin recalculé dont le
temps et le pic mémoire diffèrent. L’empreinte du journal original entier
est aussi contrôlée et signalée par `original_control`.

La réussite de l’essai exige le recours effectif à la réserve sur
`pipe_1213`, les 24 sorties horaires, le succès du processus et le défaut
hydraulique cumulé final au plus égal à 10⁻⁷ kg en valeur absolue. La
continuité des stocks de transport est vérifiée d’un pas au suivant pour
la masse et chacun des 21 emplacements de pseudo-constituants. Par pas
puis sur la journée, l’écart entre variation de stock et injections moins
soutirages et combustible doit rester inférieur ou égal à 10⁻¹⁰ fois le
maximum des stocks initial et final et de la somme des échanges positifs.
Le stock de transport doit aussi rejoindre le stock hydraulique à 10⁻¹⁰
en relatif à chaque pas. Le lecteur utilise les quantités du moteur. Il ne refait ni la simulation
ni le calcul de composition.

Le champ `reserve_pass` concerne uniquement ce nouvel essai. L’ancien
critère C05 garde ses deux témoins et son refus à 256. La comparaison
avec le brut se limite aux heures détaillées communes, sans interpolation.
Les violations de pression sont publiées indépendamment. Une seule suffit
à écarter la faisabilité en pression. L’absence de violation dans les
échantillons ne garantirait pas la faisabilité en exploitation.

## Reproduction

Appliquer le [protocole de ressources C05](../README.md#reproduction),
avec le même corpus et les mêmes limites. Depuis le conteneur backend,
lancer le test de budget puis la journée dans un nouveau conteneur avec
la cible déjà compilée. Conserver les flux réunis dans `proof.log` et
le code de retour du processus dans `status` pour chaque dossier.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_4197_reserve shared_capacity_does_not_grant_each_pipe_a_second_budget -- --exact
cargo test --locked --release -p gazflow-io --test transient_day_4197_reserve gaslib4197_shared_reserve -- --ignored --exact --nocapture
```

Depuis la racine du dépôt, remplacer `evidence` par le répertoire des
trois dossiers de mesures. Le dernier argument est facultatif pendant
l’exécution du brut.

```sh
a=docs/science/validation/transient/c05/reserve
evidence=/evidence
python3 -B -m unittest discover -s "$a"
python3 -B "$a/audit_reserve.py" back/dat "$evidence/reserve" "$evidence/reduced" --raw "$evidence/raw"
```

Le [témoin additionnel C05S](split.md) conserve le refus de cette première réserve et impose deux sorties calculées pour comparer les 324 observations du témoin à 256.
