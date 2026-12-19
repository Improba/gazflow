# D08 · Plan J/J+1 depuis l’état estimé sur le banc D04

Ce parcours reprend le plan J/J+1 à partir de la reconstruction D04 d’une conduite horizontale isotherme. Il lie l’état aux événements normalisés D07, conserve les versions du plan et produit une archive à examiner avec les droits de validation D06. Le plan est un dossier d’étude hors ligne. [Plan C10](transport-plan-c10.md) · [D04](anticipation-d04.md) · [D07](connecteurs-d07.md) · [D06](access-and-restore-d06.md)

Avant de proposer une variante à la décision, vérifier **Tous les pas concordent jusqu’à la coupure**. À la réouverture, **Relire les calculs** rapproche les preuves du plan et de l’archive. Le contrôle utilise les sorties et les traces de la file disponibles jusqu’à la coupure. [Vérification du passé](transport-plan-c10.md#entrées-et-dossier)

## De la mesure à l’état daté

1. Normaliser une source locale par le connecteur D07 protégé. Conserver le dossier v3 complet avec `observations.json`, `replay.json`, `journal.json`, `ingest-context.json` et `mapping.json`. Le rejeu D07 restitue les lectures déjà arrivées à l’instant de décision. Le lecteur hors ligne contrôle la concordance de l’attestation d’ingestion avec l’empreinte du dossier. La vérification auprès de D06 intervient à la publication vers le collecteur simulé.
2. Fournir **la même archive d’observations** au banc D04. Le rapport du cycle contient le profil de pression et de débit et le modèle effectivement utilisés pour démarrer les simulations courtes D04. Le journal contient aussi `planning-network.json`, la révision exacte de la conduite.
3. Exécuter `scripts/d08/prepare.py` avec les deux répertoires et le début physique de J en millisecondes UTC. Le programme contrôle les empreintes des archives, les checkpoints D01, les dates de réception, l’origine du réseau et la validité D04. Le fichier produit `gazflow-plan-initial/d08-v1` contient l’état et les empreintes du cycle, du journal et du rejeu. Il est immuable dès sa création.
4. Dans **Plan de transport J/J+1**, sélectionner la révision D04 et charger ce fichier sous **État de départ daté**. Les deux nominations de référence doivent déclarer `issued_at_utc` au plus tard au début de J. L’état reconstruit correspond au début physique de J. La décision suit sa publication et reste dans la période de validité. La pression ne peut avoir plus de 60 s à la décision. Une coupure antérieure à la décision et une renomination émise après la décision sont refusées.
5. Importer facultativement la prévision D03 et activer **Utiliser la prévision aux nœuds couverts à la place des nominations** pour remplacer les consignes des nœuds choisis. Les consignes à l’instant d’ouverture doivent correspondre à l’état estimé. La prévision doit être émise au plus tard au début de J. Le dossier garde le fichier des nominations et l’option de substitution. [Paramètres de conversion D03](transport-plan-c10.md#prévision-d03-à-émission-fixe)

Dans le témoin, la pression d’entrée est maintenue à la valeur de l’état estimé et les soutirages du plan viennent des entrées datées. Les calculs courts D04 et leurs prévisions de pression ne sont pas prolongés sur deux jours. L’interface ne transporte pas un profil estimé depuis un instant précédent jusqu’à J. Elle exige une reconstruction D04 à l’ouverture de J, ce qui borne le cas aux décisions contemporaines de ce début physique. Le connecteur et l’archive fournissent des preuves de provenance, sans authentifier la véracité des données sources. Le suivi de composition requis pour C09 utilise un autre mode d’état initial.

## Version et décision

Le gel fixe l’état, la décision, les nominations, la prévision et la coupure dans le dossier. Pour D08, la requête mise en file porte dans `calendar_origin.source` une empreinte SHA-256 du plan complet et de la sélection. Cette empreinte distingue par exemple deux révisions de nomination aux valeurs identiques. Les approbations D06 portent séparément sur l’empreinte persistée du résultat et du ZIP. Le dossier calculé conserve aussi les identifiants et empreintes B11 nécessaires pour relire l’ancien calcul.

Après un rejeu convergé, **Archiver pour décision** soumet la requête de la variante sélectionnée en calcul batch. Le plan contrôle la concordance de la provenance, de la révision et de l’empreinte de frontières avant de proposer le lien **Décision sur…**. Le lien ouvre l’archive dans le catalogue. En mode protégé, un validateur peut examiner cette archive précise et l’approuver. Une modification ultérieure du plan se calcule et s’archive sous de nouvelles références. [Circuit D06](access-and-restore-d06.md)

## Recette sur le banc synthétique

Utiliser le serveur jetable protégé et les binaires de test construits dans Docker. La préparation D02 produit des observations et une référence analytique séparées. La recette D08 ne transmet que les observations au connecteur, après retrait de tout capteur de vérité aval. Sur le banc, `108000000` correspond au 2 janvier 1970 à 06 h UTC. Le cycle D04 correspondant est réalisable avec une pression historique âgée de 60 s. Une décision une seconde plus tard rend cet état périmé.

```bash
"$EXAMPLES/estimate_d02" prepare "$PROOF/d02"
python3 -B scripts/d08/fixture.py "$PROOF/d02/observations.json" "$PROOF/raw"
python3 -B scripts/d07/connecteurs.py ingest --transport historian \
  --input "$PROOF/raw/historian.json" --mapping "$PROOF/raw/mapping.json" \
  --decision-ms 108000000 --replay-bin "$EXAMPLES/replay_d07" --output "$PROOF/d07" \
  --access-url "$GAZFLOW_D06_URL" --token-file "$GAZFLOW_D06_TOKEN_FILE"
"$EXAMPLES/anticipate_d04" "$PROOF/d07/observations.json" "$PROOF/d04" 108000000
python3 -B scripts/d08/prepare.py "$PROOF/d04" "$PROOF/d07" "$PROOF/etat.json" --start-ms 108000000
GAZFLOW_D08_STATE="$PROOF/etat.json" GAZFLOW_D08_NETWORK="$PROOF/d04/planning-network.json" \
  node scripts/test-d08-browser.cjs
```

La recette navigateur installe le réseau exact dans la base jetable, ouvre une première version sur nominations et substitue une prévision synthétique au format D03. Elle vérifie les refus d’un état périmé et d’une renomination postérieure à la décision. Elle contrôle le passé publié avant d’archiver une seule fois la renomination, puis recharge le dossier du plan et retrouve le même calcul B11 et la même archive. Elle relit aussi le plan antérieur. La comparaison D03 sur des données ODRÉ est séparée. Le scénario D08 est daté sur l’horloge du banc analytique et les prévisions structurelles de la recette sont fabriquées pour cette horloge. Les tests de préparation se lancent avec `python3 -B -m unittest discover -s scripts/d08 -v`.

Le script télécharge le ZIP de la proposition archivée et charge deux fois ses mêmes octets dans **Transitoire**, avec l’action **Rejouer le ZIP**. La proposition garde son identifiant de variante, sa source D08, son calcul B11 et son archive de départ. Le serveur attribue un identifiant à chaque nouveau calcul. Pour les deux rejeux, le script compare à l’original les composants vérifiés des ZIP, le calendrier des pas réellement acceptés, les projections aux instants publiés et le bilan de masse. Il utilise `python3` et le lecteur ZIP existant `scripts/validate-demo-studies.py` pour contrôler les manifestes. Le coût et l’impact sur le service ne font pas l’objet de ce témoin.

Le manifeste atteste les octets de chaque composant du ZIP, dont `network.json`. La recette compare aussi le réseau décodé à celui effectivement installé. Elle confronte ensuite l’empreinte du modèle à celle de la révision du réseau. Les deux sérialisations JSON peuvent ordonner les champs différemment.

Sur le serveur protégé, le journal `rejeu_proposition.approbations` indique la révision distincte et l’état d’attente de validation des trois archives. Une décision humaine relève du validateur habilité sur l’archive choisie. Le script ne soumet aucune approbation. Hors mode protégé, ce champ vaut `null` puisque le service ne fournit pas cet état. La recette vérifie deux exécutions sur le même service et ne mesure pas la restauration après perte d’une base ou sur un autre moteur.

## R13, prévision postérieure à la décision

Ce contrôle s’applique au même dossier C10 calculé sur l’état D08. La
première version de prévision est celle qui a servi au calcul sur les
48 heures. Elle est distincte du premier plan sur nominations seules,
que la recette continue de relire. Le dossier conserve les nominations
`D08-J-v1` et `D08-J1-v1` ainsi que la renomination `D08-J1-v2`.

Le banc tente trois substitutions à la réouverture, sans retirer les
calculs du dossier.

1. La prévision v2 est émise à 06 h 00 min 01 s UTC, une seconde après
   la décision. Le format D03 interdit de prévoir un créneau déjà ouvert.
   La v2 porte donc sur les 47 heures restantes à partir de 07 h. Le
   refus attendu vise explicitement l’émission postérieure au début de J.
   Un refus pour couverture incomplète ou pour calcul incompatible échoue
   au test.
2. Avec la prévision v1, seule la pression passe de 60 à 61 s d’âge.
   Les instants de publication, de décision et de fin de validité D04
   restent fixes. La valeur de 60 s est celle du cycle réellement fourni.
   Celle de 61 s est une contre-épreuve synthétique sur cet état.
3. Dans une copie distincte de v2, la première heure disponible augmente
   de 8 MWh PCS à 0 °C, soit un soutirage supplémentaire de 0,125 kg/s
   sur cette heure. Elle appartient au passé gelé avant la coupure de
   24 h. Le même refus d’émission est requis.

Après chaque refus, les exports du plan ouvert et du dossier calculé
doivent rester identiques au dossier v1. Le navigateur recharge ensuite
la v1, relit les calculs et rejoue deux fois le ZIP de la proposition.
Le test unitaire R13 vérifie aussi le refus d’une substitution à débit
identique mais d’identifiant différent. Il déplace la décision entre
60 et 61 s à validité D04 plus longue pour dissocier les deux limites.

Pour activer les trois substitutions et conserver les pièces, remplacer la dernière commande navigateur
ci-dessus par les commandes suivantes, sur serveur protégé et avec un
répertoire `r13` encore inexistant. Garder la sortie du lecteur séparée
du journal D10. Si le pilote ajoute l’empreinte du serveur, la conserver
en tête de ce même journal.

```bash
GAZFLOW_D08_STATE="$PROOF/etat.json" GAZFLOW_D08_NETWORK="$PROOF/d04/planning-network.json" \
  GAZFLOW_D08_R13_DIR="$PROOF/r13" node scripts/test-d08-browser.cjs > "$PROOF/d08.log"
node scripts/d08/verify-r13.cjs "$PROOF/r13" "$PROOF/d08.log"
```

Le [lecteur R13](../../scripts/d08/verify-r13.cjs) utilise Python 3.11
ou ultérieur et le lecteur D10 existant en mode de rejeu protégé. Il
contrôle les empreintes des pièces, le lien avec le résumé D10, le
calendrier, les valeurs horaires, les versions, les deux requêtes
et leur passé, le bilan et les identifiants de rejeu. Les pièces ne
contiennent aucun jeton. L’intégrité est relative aux fichiers de recette
conservés, sans signature d’origine. Un ancien journal D10 seul ne
démontre pas R13.

Dans le conteneur front, le contrôle unitaire se lance par
`npm test -- src/utils/transportPlan.spec.ts`. Cette recette ne valide
ni la précision de prévisions réelles ni une sélection automatisée
entre plusieurs fournisseurs. Le début de J et la décision coïncident
ici. La règle d’émission de la prévision porte sur le début de J, celle
de renomination sur la décision.
