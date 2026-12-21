# R14 · Périodes sans bilan observable

[Complément sur les écarts persistants des débits](../surveillance47/README.md) · Le signal est distinct de la disponibilité du bilan et des alarmes.

Sur les six essais où un défaut d’index masque les pertes, les douze
épisodes manqués coïncident avec une indisponibilité du bilan de leur
tronçon. Le premier signal applicable est reçu avant la fin physique de
chaque épisode, après 67 s pour six épisodes et 127 s pour les six autres.
La perte reste manquée dans les douze cas. Le signal indique quels bilans
manquent, et les deux tronçons sont signalés ensemble dans ces six essais.

## Résultats

| Défaut des données | Pertes manquées couvertes, amont | Pertes manquées couvertes, aval | Minutes sans perte signalées |
| --- | ---: | ---: | ---: |
| Relevé intermédiaire reçu après la clôture des mesures | 2/2 | 2/2 | 2/26 |
| Remise à zéro de l’index intermédiaire | 2/2 | 2/2 | 0/26 |
| Absence des trois index | 2/2 | 2/2 | 4/26 |
| Total | 6/6 | 6/6 | 6/78 |

Les délais sont comptés depuis le début physique, soit 7 s ou 67 s depuis
la première clôture de la perte. Pour chaque défaut et chaque tronçon,
la même trajectoire fournit le délai le plus long. Le défaut d’index y
rend le bilan non observable à la deuxième clôture de la perte. Dans
l’autre trajectoire, l’indisponibilité commence à la première clôture.
Les premiers signaux sont tous reçus 7 s après leur propre clôture.

Les deux tronçons sont indisponibles pendant chacune de ces six minutes
hors perte, soit douze minutes-tronçons sur 156 hors perte et hors amorçage.
Sur les six rejeux homologues sans index, les douze pertes ont une alarme
et aucune des 78 minutes hors perte ne présente d’indisponibilité.

L’ensemble des 35 rejeux contient 700 cycles reçus, dont 70 plus de
60 s après leur clôture. Tous les cycles commis sont reçus. Après les
35 clôtures d’amorçage, on compte 58 minutes de bilan indisponible en
amont et 82 en aval. Sur les 455 minutes sans perte hors amorçage,
62 signalent une indisponibilité sur au moins un tronçon. Les trajectoires
physiques sont réutilisées entre les scénarios, avec des défauts placés
aux instants choisis. Le terrain peut présenter des défauts communs
compatibles avec les deux bilans. Ces chiffres décrivent le banc.

[Protocole avant score](protocole.md) · [Résultats détaillés](resultats.json)

## Diagnostic indépendant

Le seul indicateur d’indisponibilité est `assessment.unobservable_sections`.
Le lecteur exige son complément exact dans `assessment.balances` pour
`up` et `down`. Avec les stocks indépendants de R14, un bilan peut être
calculé même en l’absence de prévision nominale. L’amorçage est la
première clôture et apparaît séparément. Chaque fenêtre couvre
`[premiere_cloture_utc, fin_exclue_utc[` sur les clôtures suivantes.
La première réception effective et son délai restent visibles.

Une réception après 60 s garde l’état de son bilan à sa propre clôture.
Les cycles commis sans reçu sont comptés séparément. Leurs dates
restent inconnues quand aucun reçu ne fournit l’origine, à moins de
donner `--premiere-cloture-ms` avec l’origine du rejeu. Un reçu accepté
peut encore attendre son acquittement. Les fenêtres sont calculées
sur les cycles commis. Pour un instantané de rejeu incomplet, les cycles
futurs sont hors couverture.

Le lecteur vérifie la capacité de trois messages non acquittés et la
constance des points d’index déclarés dans les reçus. Il vérifie
le format des empreintes. L’authentification du journal et la
reconstitution des bilans à partir des mesures relèvent du rejeu Rust.

## Reproduction

Les commandes utilisent Python 3.10 ou plus récent et les fichiers
`.result.json` déjà produits par `replay-shift`. Depuis la racine du dépôt,
adapter `essais` au dossier des reçus. La campagne se reproduit à partir
de la [recette de surveillance 45](../surveillance45/README.md).

```bash
essais=../proofs/recus45/essais
outil=docs/testing/surveillance46/auditer.py
python3 -B "$outil" rapport "$essais/0-late-registers.result.json"
python3 -B "$outil" campagne "$essais" | cmp - docs/testing/surveillance46/resultats.json
python3 -B -m unittest discover -s docs/testing/surveillance46 -v
```

`rapport` écrit un diagnostic JSON par tronçon. `campagne` exige les
35 fichiers attendus et restitue les compteurs d’ensemble, les comparaisons
des six essais ciblés et le détail des épisodes. Les erreurs sont écrites
sur la sortie d’erreur et produisent le code 2.
