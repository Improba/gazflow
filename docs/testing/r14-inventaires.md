# R14 · Maintenir un bilan pendant la perte de la prévision de pression

**Décision sur banc synthétique.** La variante retrouve en 60 s les trois pertes prévues pour tester la panne de prévision seule. Sur l’ensemble des douze simulations, le délai atteint encore **240 s** et une fausse alerte supplémentaire apparaît. Les deux critères globaux de délai et de faux positifs échouent. Conserver la variante comme expérience séparée, sans modifier le mode par défaut.

## Résultats sur deux témoins de conception

- **Reprise.** Pour la perte de la minute 2 à la minute 8, D05 émet à la minute 7. La variante émet à la minute 3, soit 60 s après l’annotation et 120 s après le début du premier intervalle perturbé. L’alarme d’indisponibilité est aussi présente à la minute 3.
- **Paire.** La variante retrouve les deux pertes aux minutes 4 et 11. La première attribution reste ambiguë. Le biais de débit hors borne déclenche encore la fausse alerte de la minute 16. Le rappel passe de 1/2 à 2/2 et la précision de 1/2 à 2/3.

## Résultats séparés sur les douze trajectoires de contrôle

| Critère | D05 sur la nouvelle série | Variante |
|---|---:|---:|
| Rappel des pertes | 3/9 | 6/9 |
| Précision des alarmes de perte | 3/3 | 6/7 |
| Délai médian depuis l’annotation, pertes détectées | 360 s | 60 s |
| Maximum depuis l’annotation | 420 s | 240 s |
| Maximum depuis le début de l’intervalle | 480 s | 300 s |
| Localisations uniques exactes / ambiguës | 3 / 0 | 5 / 1 |
| Créneaux négatifs avec fausse alerte | 0/414 | 2/414 |
| Pertes entièrement sans bilan | 4 | 1 |

Sur les cas `i38-01`, `02` et `03`, la référence seule manque. D05 retrouve la première perte en 420 s, manque la deuxième et retrouve la troisième en 300 s. Les trois détections de la variante arrivent à 60 s et désignent la section exacte. La mesure de pression reste inexploitable sur 83 créneaux dans les deux modes. D05 perd 106 bilans par section, amorçage compris. La variante perd 18 bilans en amont, 20 au milieu et 15 en aval.

| Régime | Créneaux | Pertes détectées D05 | Pertes détectées variante | Uniques / ambiguës variante | Faux positifs par créneau négatif variante |
|---|---:|---:|---:|---:|---:|
| Stable | 162 | 1/3 | 2/3 | 1 / 1 | 2/137 |
| Transition | 153 | 0/3 | 1/3 | 1 / 0 | 0/135 |
| Pointe | 176 | 2/3 | 3/3 | 3 / 0 | 0/142 |

**Limites observées.** Dans `i38-04`, la section amont absente reste candidate avec l’aval, où la perte a été injectée. Dans `05`, le milieu manque pendant toute sa perte. Dans `06`, les observations de la section aval manquent aux minutes 12 et 13. Le premier stock revient à 14, les deux bilans à 15 et 16. La détection à 16 intervient 240 s après l’annotation de la minute 12. Le faible soutirage de 0,13 kg/s de `07` et la borne de stock de 25 kg de `08` empêchent la confirmation. Dans `09`, le franchissement de la panne pendant une confirmation n’interrompt plus une série de bilans valides.

**Fausse alerte.** Dans `i38-10`, le débit de sortie aval est sous-estimé de 1 kg/s aux minutes 15 à 17. La borne annoncée reste de 0,025 kg/s. D05 ne dispose alors d’aucun bilan. La variante émet aux minutes 16 et 17, soit un seul épisode. Un tel défaut isolé sur la sortie terminale et un soutirage supplémentaire peuvent produire le même résidu. Le bilan seul ne permet pas de trancher. Les deux derniers témoins sans perte, avec ou sans panne de prévision, ne déclenchent aucune alarme de perte.

## Règle expérimentale

Le [témoin historique](r14-horloge.md) reste reproductible avec le détecteur D05. Son plafond de 120 s et son délai défavorable de 300 s sont conservés. Une panne de trois minutes interdit à ce détecteur d’émettre à temps, car son admission exige une prévision à chaque extrémité de l’intervalle. Même une confirmation immédiate au retour de la prévision serait tardive.

Le [détecteur expérimental](../../back/crates/gazflow-study/src/incidents_r14.rs) autorise un bilan sans prévision dans un cas précis. Le banc doit fournir les débits moyens de l’intervalle et ses deux inventaires successifs, horodatés et bornés indépendamment du cycle de pression. Le nouvel [exécutable](../../back/crates/gazflow-study/examples/diagnose_r14.rs) exige un schéma d’entrée distinct. Cette déclaration est une hypothèse du générateur synthétique. Le code ne démontre ni l’indépendance d’un stock estimé sur site ni la justesse des bornes d’un instrument. Si la reconstruction du stock dépend du cycle absent, cette variante ne convient pas.

La prévision absente reste signalée et rend toujours le contrôle des pressions indisponible. Aucune prévision de remplacement n’est inventée. Une section en retard est absente à l’heure du calcul. Son absence efface la confirmation en cours et rend aussi impossible le bilan au premier point de reprise. Les autres sections peuvent confirmer une perte, mais la section absente demeure candidate. L’historique des confirmations ne se réinitialise pas au seul changement de disponibilité de la prévision.

## Conditions et coût de l’information

Chaque minute, pour chaque volume, le banc fournit deux débits avec bornes de 0,025 kg/s et un stock avec borne de 0,5 kg. Le contrôle utilise deux stocks consécutifs. La demi-largeur du bilan vaut donc 0,05 + 1/60, soit 0,0667 kg/s. Pour une observation donnée, le résidu doit dépasser strictement 0,3667 kg/s sur deux pas consécutifs. Avec deux stocks bornés à 25 kg, la même règle exige un résidu supérieur à 1,1833 kg/s. Ces exemples portent sur le résidu mesuré. Ils ne donnent pas une taille minimale de fuite détectable en exploitation.

La variante conserve le détecteur D05 et lui ajoute un stock antérieur et un compteur par section. Le coût supplémentaire de mémoire croît avec le nombre de sections. Le banc à trois volumes suppose neuf observations de débit ou de stock à chaque minute, avec synchronisation et bornes connues. Il ne chiffre ni le coût d’acquisition, ni le temps réel de collecte et de transport, ni une garantie de temps CPU en production.

## Protocole et temps mesuré

Les [critères et scénarios](r14-inventaires.json) ont été fixés avant le premier passage de la nouvelle série. Son empreinte SHA-256 est `d059328d10b6b37e992cfa866da67dda2a4f61583f50e38b137b0bda441d588f`. Les douze trajectoires synthétiques, soit 491 créneaux, utilisent de nouvelles graines, phases, livraisons et variations de stock. Les trajectoires restent entières. Aucun créneau de la série D05 réservée ou des témoins historiques ne contribue à ce score.

Les deux exécutables lisent les mêmes trames et seuils, avec des enveloppes de fichiers différentes. Le [lecteur](../../scripts/incidents-d05/inventory_r14.py) vérifie à chaque minute les bilans, les localisations, les alarmes de disponibilité et de dérive, puis compare un rejeu tronqué à la première moitié de chaque trajectoire. Les annotations restent dans un fichier distinct ouvert pour la notation. Le scoreur D05 conserve l’appariement un à un, les périodes sans mesure, les pertes manquées et les localisations à la première émission.

L’horloge D05 démarre au point qui clôt le premier intervalle de débit perturbé. Un second indicateur part du début de cet intervalle et ajoute donc 60 s au délai D05. Les deux incluent les créneaux d’indisponibilité avant émission. Ce sont des délais de rejeu sur archive. La simulation suppose les observations ponctuelles disponibles à leur date et supprime les observations en retard, sans file d’attente, traitement en temps réel ni rattrapage rétroactif.

## Reproduire hors ligne

Dans le conteneur backend, depuis `/app/back`, définir `PREUVE` sur un répertoire neuf et inscriptible. Les chemins ci-dessous utilisent la cible Cargo habituelle du dépôt.

```bash
cargo test --locked --offline -p gazflow-study --test incidents_d05 --test incidents_r14
cargo build --locked --offline -p gazflow-study --example diagnose_d05 --example diagnose_r14
S=../scripts/incidents-d05
B=target/debug/examples
python3 -B -m unittest discover -s "$S"
python3 -B "$S/verify_holdout.py" "$B/diagnose_d05"
python3 -B "$S/inventory_r14.py" "$B/diagnose_d05" "$B/diagnose_r14" "$PREUVE"
python3 -B "$S/inventory_r14.py" "$B/diagnose_d05" "$B/diagnose_r14" "$PREUVE-bis"
diff -r "$PREUVE" "$PREUVE-bis"
```

Le fichier `summary.json` sépare les témoins (`clock`) du contrôle sur trajectoires entières (`holdout`). Chaque répertoire conserve les observations, les annotations, les sorties brutes, les préfixes et les scores avec périodes non observables par section. Les deux booléens `delay_ok_detected` et `no_false_alarm` caractérisent les résultats, indépendamment du succès technique du rejeu. Le premier ne couvre que les pertes détectées. Une perte non appariée compte comme un échec du rappel. Les empreintes des fichiers du passage et des deux exécutables sont dans `index.json`. Les empreintes des exécutables dépendent de la compilation.

Les résultats détaillés sur les douze trajectoires doivent reproduire les empreintes suivantes. Chacun de ces deux fichiers inclut les pertes, les fausses alertes, les autres familles de diagnostic et les périodes sans mesure.

| Fichier dans `holdout` | SHA-256 |
|---|---|
| `d05-score.json` | `85f644376cf5b28e1fc89e574ef7fd12f2e272feb5ecd33c3425ad939ae31576` |
| `r14-score.json` | `671b3fa0b04bb666cd155f84b51f4ee4990238bf3c099f02cb34208e091b6d88` |
