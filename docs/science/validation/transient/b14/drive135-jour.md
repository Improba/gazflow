# Réseau dérivé du 135, trois journées avec loi synthétique sur CS2

Cette expérience de sensibilité porte exclusivement sur une copie en mémoire
du réseau. Les deux matrices publiques B14 et B14-BIS restent refusées sur
le 135. Leur fichier de commandes, leurs coefficients d’entraînement et les
[preuves de puissance](power135.md) sont conservés. Une réussite ici ne
valide ni l’entraînement réel ni une journée sur le réseau public.

## Sélection avant intégration

Le [tri des hypothèses](commandes135.md) a produit 30 enregistrements.
Le premier candidat commun est le 11, avec équilibre à froid en service
et en indisponibilité, à une maille par conduite et à 2 km au plus.
Le candidat et les réglages ci-dessous sont figés pour toute la suite.

| Objet | Identité |
|---|---|
| Réseau public vérifié avant copie | `8ad00a5844050f5a129b01439edeba835d613c2f136888bf4afab5a3fa87d4b5` |
| Réseau synthétique simulé | `d175a3627b57001d9939069f8e18b92194fbf4474a39fadf0d8b35b49e373353` |
| Marqueur de chaque ligne | `B14-DERIVED135` |
| Candidat réservé à cette copie | `synthetic-CS2-11` |

Les coefficients de consommation de `drive_2` passent de (0,01, 0, 0)
à (0, 3, 0) dans la copie. La puissance chimique y vaut trois fois la
puissance à l’arbre. Le PCI reste à 50 MJ/kg. Les 28 autres stations
restent en dérivation avec leur loi publique. Le banc vérifie les deux
empreintes après construction et refuse d’appliquer deux fois la dérivation.
Les contrôles de pression, de débit, de machines, de stock, de convergence
et du bilan signé limité à 10⁻⁷ kg sont ceux de la [journée B14](journee.md).
Il n’y a pas de changement de précision pour ces trois calculs.

La seule station commandée en compression est `compressorStation_2`,
configuration `config_1`, à 61 bar absolus au refoulement. `source_4`
reste à 50 bar absolus et fournit le complément de débit. Les autres
injections en kg/s sont 28,6, 49,6, 28, 79,6 et 119,6 aux sources 1, 2,
3, 5 et 6. Pendant l’indisponibilité, la source 2 fournit zéro et la
source 5 fournit 129,2 kg/s dès le départ. Les 99 soutirages valent chacun
40 % de la [nomination](nomination135.md) avant modulation. Le retrait
global de base est de 345,4 kg/s. Modulation horaire de ±1 % au nominal
et en indisponibilité, pointe à +3 % à 6 h. Le maillage maximal est de
2 km, avec TR-BDF2 et un pas imposé plafonné à 300 s.

## Mesures et contrôles indépendants

Le [test Rust](../../../../../back/crates/gazflow-io/tests/support/synthetic_days.rs)
conserve le stock recalculé par intégration des densités, la masse nette
entrée cumulée par le schéma et le résidu signé, à l’origine et à chaque
pas accepté. Il relève les six injections, les extrema des 99 soutirages
uniformes, le flux local à `sink_71`, celui à l’entrée de `pipe_125`, le
débit livré, la loi active de CS2, la machine et la turbine. Le journal de
chaque cas conserve aussi les extrema et couvertures du bilan B14, les
marges de toutes les bornes, les motifs de refus et l’empreinte des états.

Le [lecteur](check_drive135_days.py) confronte le premier point au tri
stationnaire sur la même maille. Il reconstitue la demande à chaque pas
par interpolation horaire. La tolérance de 10⁻¹² kg/s sur la demande
prescrite reprend le contrôle de nomination. Les débits imposés ne
constituent pas des mesures de livraison. Pour chaque observation, il
vérifie ces relations supplémentaires.

* La différence entre stock recalculé et stock initial, diminuée du flux
  intégré, concorde avec le résidu cumulé à 10⁻⁷ kg plus 10⁻¹⁰ du stock
  initial près. Les extrema hors état initial doivent retrouver le bilan
  des seuls pas acceptés à la précision relative de sommation de 10⁻¹⁰.
* Pour la machine unique, la puissance à l’arbre doit retrouver le produit
  du débit massique par la hauteur divisé par le rendement. La turbine doit
  déclarer cette puissance et une entrée chimique triple. Le lecteur
  conserve les tolérances du tri, 10⁻⁹ en relatif ou 10⁻⁶ W en absolu.
  Les contrôles de débit et de combustible restent à 10⁻⁶ kg/s.
* La conduite 125 est orientée de `sink_71` vers `source_4`. L’opposé du
  débit à son premier port doit égaler le soutirage 71 plus la livraison
  de CS2 plus son combustible. Le prélèvement s’effectue à l’aspiration.
  Il entre déjà dans le débit entrant de la station et le rapport ne
  déclare donc aucun nœud de combustible externe. À l’équilibre seulement,
  la source 4 doit fournir 40 kg/s plus le combustible. Imposer cette
  égalité en transitoire ignorerait le stock de la conduite.
* Lorsque la consigne est active, le refoulement doit atteindre 61 bar à
  1 Pa près. Les limites actives et les violations restent consignées.

Cette vérification utilise les observations publiées par le moteur.
Elle ne reproduit pas indépendamment l’intégration hydraulique ou la
quadrature des débits entre les pas. Un arrêt laisse un dernier état
observé, sans stock final de journée.

## Lancement en deux phases

Reprendre le journal du [tri dérivé](commandes135.md) identifié par
`TRI`. Depuis `/app/back` dans le conteneur limité du banc, exécuter
la première commande puis la seconde deux fois dans des processus
distincts. Conserver les statuts et les flux stderr intégraux dans deux
fichiers neufs `N1` et `N2`. Chaque ligne JSON peut dépasser 400 ko.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::synthetic_days::separate_network_and_controls -- --exact --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active active135::synthetic_days::nominal -- --ignored --exact --nocapture --test-threads=1
```

Depuis la racine du dépôt, contrôler les journaux, même en cas de refus.

```sh
A=docs/science/validation/transient/b14
python3 -B "$A/test_drive135_days.py"
python3 -B "$A/check_drive135_days.py" --screen "$TRI" --nominal "$N1" "$N2"
```

Après réussite des tests, du nominal et de son rejeu seulement, exécuter
la paire suivante deux fois depuis `/app/back`, avec les mêmes limites,
et conserver les flux stderr `PO1` et `PO2`.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active active135::synthetic_days::peak_outage -- --ignored --exact --nocapture --test-threads=1
```

Depuis la racine, contrôler l’ensemble.

```sh
python3 -B "$A/check_drive135_days.py" --screen "$TRI" --nominal "$N1" "$N2" --others "$PO1" "$PO2"
```

Le lecteur compare chaque ligne complète hors durée de calcul. Le code
0 suppose une copie identique et un résultat admis sur le seul périmètre
fourni. Le code 1 signale un refus numérique ou scientifique. Le code 2
signale une preuve absente, incohérente ou un rejeu différent. Conserver
les échecs sans ajuster les hypothèses sur les journées observées.

## Résultat des deux passages par variante

Le lecteur a admis la paire nominale avant les deux autres journées.
Les six intégrations ont atteint 86 400 s en 288 pas acceptés sans
rejet. Les 289 enregistrements par cas incluent l’équilibre initial.
Les trois paires de lignes sont identiques hors durée de calcul.
La plus petite marge de pression vaut 2 001 325 Pa dans chaque cas,
avec la borne haute de `innode_1` atteignant cette marge dès le départ.
Le tableau présente le stock total des conduites et la masse nette
entrée, combustible compris dans le bilan.

| Variante | Stock initial, kg | Stock final, kg | Flux net intégré, kg | Résidu signé, kg |
|---|---:|---:|---:|---:|
| Nominal | 207 760 789,379 | 207 785 035,457 | +24 246,078 | −1,522 × 10⁻⁹ |
| Pointe | 207 760 789,379 | 207 679 426,062 | −81 363,317 | +6,376 × 10⁻⁹ |
| Indisponibilité | 207 758 591,453 | 207 782 817,730 | +24 226,277 | +1,226 × 10⁻⁸ |

Les bornes de débit ci-dessous incluent le départ. Elles décrivent
la station 2, seule en compression.

| Variante | Débit livré minimal et maximal, kg/s | Combustible minimal et maximal, kg/s |
|---|---:|---:|
| Nominal | 36,268308 à 37,221027 | 0,070204 à 0,072141 |
| Pointe | 36,511111 à 38,614312 | 0,070696 à 0,074996 |
| Indisponibilité | 36,268404 à 37,220576 | 0,070204 à 0,072140 |

La pointe consomme 81,36 t du stock des conduites tandis que le nominal
le reconstitue de 24,25 t. La compensation de l’indisponibilité déplace
des injections dès l’initialisation et change le stock de départ. Ces
journées ne démontrent donc ni la répétabilité physique d’une succession
de pointes ni une économie de combustible à stock final commun.

| Variante | Empreinte SHA-256 des états acceptés et rapports de stations |
|---|---|
| Nominal | `903324e52b56276bda7c895033d97cd2d1e3c387e5cb6e47cc3c5258d79f1125` |
| Pointe | `3eb753ada0970441ebad28ef7e4e3f8f85898d3539dcfc0446b9ed291e4b5f53` |
| Indisponibilité | `e466c10c6efc76ddf0d17b36f5bda10a46ebc192710d5a57537e6a42f54d6586` |

Ces résultats portent uniquement sur `synthetic-CS2-11`, avec
`drive_2` modifié. Les hypothèses énergétiques publiques et les refus
sur les deux matrices d’origine demeurent inchangés.
