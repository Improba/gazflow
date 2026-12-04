# Reproduction des trois constats de régulation sur la version 0.2.0

Le [patch de diagnostic](45037d4.patch) modifie uniquement trois tests du commit audité `45037d4`. Il conserve le solveur historique et son paramétrage. Chaque sonde appelle `solve_steady_state` et compare les sorties à une propriété physique indépendante.

| Constat | Essai | Valeurs mesurées sur le commit audité | Condition physique violée |
|---|---|---|---|
| A-C1 | Alimentation à 70 bar, 30 km DN700, régulateur réglé à 20 bar, soutirage de 8 Nm³/s | Pression juste avant le régulateur de 20,000643 bar, aval de 20 bar, débit du régulateur de 511,91027 Nm³/s | Le débit du régulateur doit alimenter l’unique soutirage, soit 8 Nm³/s. |
| A-M3 | Même gaz et mêmes pressions de 10 et 9 bar, ouverture maximale, coefficients Cv de 100 et 25 | Débits de 2 342,964 et 395,353 Nm³/s, rapport de 0,168741 | À état du gaz et facteurs installés fixés, la formule de débit est linéaire en Cv, d’où un rapport de 0,25. |
| A-M4 | Alimentation à 70 bar, conduite de 25 km, deux régulateurs en série réglés à 30 puis 35 bar, soutirage de 5 Nm³/s | Les deux modes sont actifs. La pression passe de 30 à 35 bar au second régulateur et son débit vaut −58 357,23 Nm³/s. | Un régulateur passif ne peut pas relever la pression dans le sens du soutirage. |

Les pressions et débits de ce tableau conservent les conventions de sortie historiques. Dans le noyau v2, les pressions sont exprimées en Pa absolus et les débits en kg/s.

Depuis une copie dédiée du dépôt au commit audité, appliquer le patch puis lancer la commande de test dans le conteneur de développement. Le résultat de référence comporte trois échecs. Les [tests des lois locales](../../../../../back/crates/gazflow-core/tests/complementary_elements_l5a.rs) et les [tests Cv](../../../../../back/crates/gazflow-core/tests/cv_valve.rs) exercent le noyau v2. La qualification de la solution de réseau attend le raccordement des organes à son point d’entrée stationnaire.

```sh
git apply /chemin/vers/45037d4.patch
docker compose run --rm --no-deps -T back cargo test --locked --lib test_audit_l5a_ -- --nocapture
```
