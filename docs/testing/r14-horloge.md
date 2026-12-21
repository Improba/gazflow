# R14 · Panne de référence pendant une perte simulée

**Résultat du banc.** Sur le premier témoin, une perte retrouvée, une perte masquée et une fausse alerte donnent une précision et un rappel de 0,5. Sur le second, la première émission arrive **300 s après le début de la perte**, au-delà des 120 s du banc réservé. Les deux observations révèlent des limites de la détection. La reproduction des témoins vérifie le comportement du code, sans valider le délai de détection sur ces nouvelles situations.

Le [protocole](r14-horloge.json) a été figé avant le passage. Il traite deux trajectoires de conception distinctes des 627 créneaux réservés de [D05](incidents-d05.md). Le détecteur Rust reçoit les observations et les seuils D05 uniquement. Le lecteur applique ensuite l’appariement un à un de D05 aux annotations. Il contrôle indépendamment les bilans, les candidats, les heures et les absences. Les seuils de confirmation et les verdicts historiques restent inchangés.

Une [variante expérimentale à inventaires indépendants](r14-inventaires.md) ramène le délai du second témoin à 60 s. Sur douze trajectoires supplémentaires, son maximum reste de 240 s et une fausse alerte supplémentaire apparaît. Les résultats des deux témoins historiques ci-dessous restent ceux de D05.

## Deux trajectoires à la minute

La minute 0 correspond à l’origine Unix synthétique. Les intervalles indiqués incluent leurs deux bornes. Deux volumes de contrôle en série conservent chacun 100 000 kg et un débit nominal de 10 kg/s. Les pressions sont fixes à 6 MPa absolus. La perte prescrite de 1 kg/s réduit le débit aval d’autant. Ces signaux isolent le calcul du diagnostic. Ils ne simulent ni la dynamique d’une fuite ni la fiabilité des capteurs.

| Témoin | Panne de référence | Bilan inexploitable après le démarrage | Pertes et premières émissions |
| --- | --- | --- | --- |
| 18 créneaux | Minutes 10 à 12 | Minutes 10 à 13 | Perte de 3 à 8, émission à 4. Perte de 10 à 12 entièrement masquée. Fausse alerte à 16. |
| 10 créneaux | Minutes 2 à 4 | Minutes 2 à 5 | Perte de 2 à 8, émission à 7. |

Le bilan de la minute 0 manque aussi sur chaque trajectoire, faute de stock antérieur. Les deux pressions deviennent inexploitables pendant l’absence de référence. Dans les deux cas, l’alarme d’indisponibilité est émise 60 s après la coupure. Au retour, le calcul exige deux stocks consécutifs associés à une référence, puis deux bilans consécutifs dépassant le seuil. Sur le second témoin, la référence revient à 5, le premier bilan à 6 et la détection à 7. Le délai de 300 s inclut toute la panne.

Sur le premier témoin, la borne d’erreur du débit d’entrée amont est élargie à 0,30 kg/s de 3 à 5. À la première émission, les deux sections sont candidates. À 6, seule la section aval reste candidate, **120 s après l’alerte et 180 s après le début de la perte**. L’attribution initiale reste ambiguë dans le score. La résolution ultérieure exige une attribution correcte au sein du même épisode, avant la fin de la perte. Un rejeu limité aux minutes 0 à 5 restitue les mêmes diagnostics jusqu’à la dernière minute ambiguë.

Aux minutes 15 et 16, une erreur artificielle de mesure de −1 kg/s excède la borne déclarée du débit de sortie. Il n’y a alors aucune perte. L’alarme de la minute 16 est fausse malgré l’attribution unique. Le taux de faux positifs par créneau négatif sur cette trajectoire est de 1/9. Une émission exactement à la date cible ou après elle, une heure dupliquée et un saut de grille sont chacun refusés sans diagnostic partiel. Une lacune explicite conserve la grille.

## Rapprochement D10

Le lecteur [compare_r14.py](../../scripts/incidents-d05/compare_r14.py) vérifie séparément les champs D05 et H₂-SimNet de [D10](recette-d10.md). Il reconstitue la décision de perte sur les archives D05 et recalcule les scores sur les dix simulations réservées. Les identifiants et graines de développement et d’évaluation sont disjoints. Les fenêtres d’une même simulation restent ensemble. Les deux trajectoires supplémentaires ne servent ni au calage ni au recalcul du score réservé.

| Régime réservé | Créneaux | Pertes retrouvées | Localisations uniques à l’émission | Ambiguës | Faux positifs par créneau négatif |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stable | 241 | 2/3 | 1 | 1 | 0/198 |
| Transition | 193 | 1/2 | 1 | 0 | 0/171 |
| Pointe | 193 | 2/2 | 1 | 1 | 0/147 |

Les cinq détections réservées interviennent après 60 s. Une perte de transition est entièrement masquée. Les [pièces H₂-SimNet](../science/validation/series/h2-simnet/README.md) décrivent le scénario nominal `down` simulé, dont les étiquettes sont nulles. Les 210 000 valeurs de 14 voies couvrent 15 000 secondes évaluées. Les fenêtres temporelles de ce même scénario ne constituent pas des simulations d’incident indépendantes. Cette source n’établit aucun rappel sur incident réel.

## Reproduction hors ligne

Depuis la racine du miroir dans le conteneur de test D05, choisir un dossier de preuves accessible en écriture dans `PREUVE`, avec un sous-dossier `temoin` encore inexistant. L’exemple Rust est celui de `gazflow-study`. Aucun serveur ni réseau n’est nécessaire.

```bash
(cd back && cargo build --offline --locked -j 1 -p gazflow-study --example diagnose_d05)
S=scripts/incidents-d05
python3 -B "$S/clock_r14.py" --replay "${CARGO_TARGET_DIR:-back/target}/debug/examples/diagnose_d05" "$PREUVE/temoin" > "$PREUVE/score.json"
python3 -B "$S/clock_r14.py" "$PREUVE/temoin" | cmp - "$PREUVE/score.json"
python3 -B "$S/counter_r14.py" "$PREUVE/temoin"
```

Les commandes suivantes nécessitent le dossier externe de D10 et son rapport JSON préalablement produit.

```bash
python3 -B "$S/compare_r14.py" "$ARCHIVES" "$D10" "$PREUVE/temoin" > "$PREUVE/rapprochement.json"
python3 -B "$S/counter_r14.py" --archives "$ARCHIVES" --d10 "$D10" "$PREUVE/temoin"
```

Le passage de référence a reproduit le score octet par octet. Seize contre-épreuves sur les pièces du détecteur et quatre sur les champs historiques de D10 ont réussi. L’index lie les observations, les annotations, les diagnostics, les refus et les empreintes des fichiers. Les empreintes identifient le passage conservé. Un binaire reconstruit dans un autre environnement peut différer. Le détecteur et le serveur D10 sont deux exécutables distincts.

| Pièce de référence | SHA-256 |
| --- | --- |
| Protocole avant essai | `cb3f4dfcef8f1a7c188021c0956745131f603c84b43587efd84f0d3a0d508a37` |
| Exemple Rust exécuté | `3cc373bf4cd97282f2ead27693645b9649206aa183e21875c2cb70e9804bca60` |
| Index des pièces | `75eddfd5f25c54d166f0818667fcdc15ff835f0ef10aa70d44b0d52eb3facdf4` |
| Score des deux témoins | `27113fea91fb8807aab075bce4bbdef371bacd23302fd73c7e811631271b1285` |
| D10 ce23221 | `30ca4dbca6ca6e403dce539e65a9e358df182ac6443677387ff76d4dadbb4ca4` |
| Rapprochement | `3bc9ddc5d9bf0bf8e52747ccdd7801ad3bc4bb269c5758d55305be2e41f30262` |

## Relecture du 21 décembre avec reprise du journal

Le [journal de surveillance](surveillance40.md) a besoin de relire les types
`Location`, `Alarm`, `Balance` et `Assessment`. Le [contrôle R14](../../scripts/incidents-d05/clock_r14.py)
vérifie l’empreinte de la source Rust courante puis, en mémoire, celle du
protocole initial après retrait de ces quatre ajouts de `Deserialize`.
Le protocole, les scénarios, les règles de détection et le scoreur sont
inchangés. Les nouveaux index indiquent aussi l’empreinte de la source
courante. L’index historique ci-dessus garde sa valeur d’origine.
Les deux fichiers de scores sur les douze trajectoires de
[contrôle indépendant](r14-inventaires.md) reproduisent leurs empreintes.
