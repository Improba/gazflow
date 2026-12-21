# E04 · Énergie livrée pour un décompte de validation

[Contrôle de seize journées publiées par Foothills](../science/validation/comptage-e04/foothills/README.md)

La recette R19 reconstitue par intervalle le volume corrigé et le produit par le PCS déclaré à la même référence. Elle conserve les provenances, la qualité, les substitutions, les bornes d’incertitude et les périodes sans mesure exploitable. L’outil lit des fichiers locaux. Le décompte sert à la validation. Toute habilitation de comptage réglementaire ou de facturation reste hors programme. [Équations et conventions](../science/model/comptage-energie-e04.md)

## Rejouer R19

Depuis la racine du dépôt, utiliser Python 3.10 ou supérieur avec les données de fuseaux horaires du système.

```sh
python3 -B -m unittest discover -s scripts/comptage-e04 -v
python3 -B scripts/comptage-e04/comptage.py scripts/comptage-e04/r19.json
python3 -B scripts/comptage-e04/odre.py docs/testing/corpus/synthetic/odre
```

Le témoin fournit 100 m³ par heure à la même référence et un PCS de 11 kWh/m³ pendant deux heures. La première heure part de 50 m³ à double pression absolue, à température et facteurs `Z` identiques. La deuxième utilise une substitution explicitement déclarée en volume de référence. Le résultat est de 2 200 kWh sur 200 m³. Les bornes de test de ±1 m³ et de ±0,1 kWh/m³ par heure donnent une enveloppe de 2 158,2 à 2 242,2 kWh. Un contre-essai enlève une heure. Il affiche un sous-total connu de 1 100 kWh et une couverture énergétique de 3 600 s sur 7 200 s. Le total de la fenêtre est alors `null`.

## Préparer une archive

- `scope` identifie le périmètre de livraison. `grid` contient le début UTC, la fin UTC et le pas en millisecondes entières. Fournir des intervalles alignés à cette grille. L’ordre des entrées peut varier. Les doublons et intervalles qui se chevauchent sont refusés.
- `basis` contient `metering_pressure_pa_abs`, `metering_temperature`, `gas_basis` égal à `dry`, `combustion_temperature` et `calorific` égal à `gross`. Les températures utilisent les identifiants `c0`, `c15`, `c20`, `f60` et `c25`, ce dernier réservé à la combustion.
- Chaque observation déclare `source`, `quality`, `value` et `absolute_bound`. La qualité est `good`, `suspect`, `bad` ou `missing`. Les deux premières peuvent contribuer au calcul avec leur indicateur d’origine. Pour `missing`, la valeur et la borne sont `null`. Pour `bad`, une valeur brute peut être conservée avec une borne `null`. Le registre `sources` décrit pour chaque identifiant la catégorie, la référence et la version de méthode. Une source `substituted` exige en plus un motif. Les catégories `measured` et `synthetic` distinguent les données de départ.
- Le volume provient soit de `reference_volume_m3` assorti de `volume_basis`, soit des cinq champs `volume_m3`, `pressure_pa_abs`, `temperature_k`, `compression_meter` et `compression_reference`. `pcs_kwh_m3` porte le PCS du volume livré et exige un objet `pcs_basis` identique à la base d’étude. Le rapport affiche séparément les couvertures de volume et d’énergie. Il cite les empreintes des fichiers lus et la version de la reconstruction.

## Rapprocher un audit C04

`comptage.py ARCHIVE --c04 RÉFÉRENCE` accepte un objet `gazflow-comptage-c04-reference/v1` avec `scope`, `start_utc_ms`, `end_utc_ms`, `gas_basis`, `source` et `audit`. Placer dans `audit` le `delivery_audit` cumulé de C04. Indiquer comment le caractère sec du gaz et les bornes UTC ont été établis. La durée cumulée doit couvrir la fenêtre à une microseconde près. Le pont exige le même périmètre, la même fenêtre, un volume à la même référence, une température de combustion identique et une couverture E04 complète. Les écarts E04 moins C04 sont publiés en kWh et en m³. En cas d’indisponibilité du volume C04, l’écart volumique reste `null` et l’énergie peut être comparée. [Audit transitoire C04](../science/validation/transient/c04-delivery/README.md)

Le [témoin archivé](../../scripts/comptage-e04/c04-reference.json) reprend la livraison de méthane pur sec à `sink`, sur 40 s, avec comptage à 15 °C et combustion à 25 °C. Le test part du soutirage prescrit de 10 kg/s et des constantes molaires du méthane pour retrouver 6 168,214434278367 kWh et 588,387661086398 m³. Les écarts à C04 sont de −1,22 × 10⁻¹² kWh et +7,33 × 10⁻¹⁴ m³. Il s’agit d’un rapprochement entre deux calculs partageant les constantes du gaz sur ce témoin synthétique. La requête native porte l’empreinte `b42104bc5c05991bcd358501b3bc41ba86933cf22cb1b058233d89b97903dc01`. Le résultat natif porte l’empreinte citée dans le témoin.

## Comparer les agrégats ODRÉ

Le script vérifie l’empreinte du CSV, le périmètre, la date et les 24 créneaux de chaque profil. Le manifeste documente pour les deux agrégats l’unité MWh PCS à 0 °C. La journée de distribution commence à 06 h locales et celle des centrales à 00 h locales. Les bornes sont rapportées en UTC. Les écarts ci-dessous proviennent des deux agrégats publiés et sont conservés sans ajustement. Le corpus fournit des énergies agrégées. Un rapprochement avec un volume ou un PCS de compteur local demanderait d’autres données. [Corpus figé et provenance](corpus/synthetic/odre/README.md)

| Profil | Somme des heures (MWh PCS) | Total publié (MWh PCS) | Écart somme − total (MWh PCS) |
| --- | ---: | ---: | ---: |
| Distribution, 14 janvier 2025 | 1 610 554 | 1 610 565 | −11 |
| Distribution, 16 août 2025 | 94 680 | 94 693 | −13 |
| Centrales, 14 mars 2025 | 136 518,453494 | 136 518,453494 | 0 |
