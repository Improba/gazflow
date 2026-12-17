# D04 · Anticipation cyclique sur une conduite analytique

Le module `gazflow_study::anticipation` reconstruit l’état avec D02 à chaque émission D01. À partir du débit et des deux pressions estimés, il initialise les quatre cellules d’un calcul transitoire GazFlow. Le profil de pression au carré est interpolé entre les deux nœuds. Les températures et la composition sont fixes. Le calcul intègre le stockage de gaz, la continuité et la quantité de mouvement avec un pas imposé d’au plus 60 s.

La méthode causale de référence reprend la même heure historique étudiée dans D03, à la minute et en UTC pour ce banc. Chaque nœud du profil utilise la pression amont et le soutirage de la même minute la veille, dans leur révision accessible à l’émission. D02 fournit les points d’origine. La variante de pointe augmente le soutirage de 40 % sur la première minute puis conserve ce facteur. Une même résolution par variante fournit les horizons de 15 et 60 min. Le hachage du profil et celui des conditions limites effectives permettent de retrouver les versions employées. Les séries ODRÉ de D03 restent réservées à la prévision de demande agrégée, dans une campagne distincte.

Le [protocole figé](anticipation-d04-protocole.json) fixe les horizons, les seuils et les critères avant exécution. Le témoin utilise les observations synthétiques de D02 et sa vérité hydraulique analytique à part. La pression de référence, calculée avec la relation stationnaire indépendante, évalue les prévisions nominales aux minutes de publication. Les écarts incluent le bruit historique et les effets de stockage pendant ces variations lentes. La première limite est le premier échantillon aval sous 5 995 000 Pa absolus. Le journal donne son encadrement entre deux observations numériques. Une limite franchie entre deux pas et revenue avant le suivant peut échapper au calcul.

## Reprise et réutilisation

- Une pression âgée de 60 s reste admissible. L’intervalle nominal et les diagnostics D02 sont publiés avec l’état. Le cycle marque une pression historique admissible comme dégradée. Les états trop anciens, incomplets, conflictuels ou hors du domaine du banc sont refusés.
- Au redémarrage, la dernière publication fournit le checkpoint D01. Chaque créneau jamais publié reçoit un rapport. Les créneaux dont le retard dépasse 60 s portent `catch_up_expired`. Les autres réutilisent uniquement les observations qui étaient déjà arrivées à leur instant logique. `valid_through_utc_ms` et `state_valid_at_processing` décrivent la validité de l’état initial au moment du traitement. Une prévision peut couvrir un horizon plus long que cette validité.
- Chaque rapport et son checkpoint sont publiés ensemble dans un fichier exclusif et synchronisé. Une relance vérifie le protocole et l’identité de l’archive. Les anciens rapports et le plan approuvé conservent leurs empreintes. Le banc consigne le temps de calcul, le temps avec publication et le temps de remise en route du processus. Le budget, coopératif, est contrôlé entre les pas acceptés. Un pas déjà engagé peut dépasser l’échéance et la variante en cours est alors signalée sans résultat utilisable. Le budget de calcul exclut le démarrage et le stockage. L’audit contrôle aussi le temps avec publication.
- D05 peut lire les rapports `gazflow-anticipation/v1` dans `cycles/`. Les champs `status`, `confidence`, `pressure_freshness` et les diagnostics D02 permettent de détecter les fenêtres indisponibles. Chaque échantillon accepté porte son instant UTC, la pression absolue et le débit à l’aval, l’inventaire et l’erreur de bilan massique. La première limite est bornée, ou absente dans la couverture observée. Un consommateur qui compare les variantes doit lire la couverture et l’empreinte effectives de chaque fenêtre.
- D08 réutilise dans les cycles valides l’objet `planning_state`, qui contient l’état et le modèle d’ouverture, ainsi que l’empreinte de `planning-network.json`. Le lot D08 rapproche ces éléments de l’archive reçue par D07 et vérifie à nouveau la validité à la décision. [Parcours D08](transport-plan-d08.md)

Le domaine du banc est une seule conduite horizontale, de 5 à 7 MPa absolus et de 4 à 20 kg/s en écoulement direct. Le gaz idéal, le frottement pleinement rugueux et la température fixe servent au témoin. Les intervalles D02 concernent l’état initial. La prévision hydraulique n’a pas d’intervalle probabiliste qualifié. Aucune mesure de terrain synchronisée n’a participé à la campagne. Les simulations de réseaux actifs, le transport thermo-compositionnel, l’archivage continu et la reprise avec une nouvelle archive constituent des validations distinctes.

## Résultats du banc

Les 15 cycles du parcours continu donnent 40 fenêtres complètes. Trois cycles dépassent l’âge maximal de la pression et deux autres perdent toute ancre dans la fenêtre D02. Après l’interruption, deux créneaux sont explicitement périmés et 32 fenêtres restent complètes. Les rapports communs conservent leurs états, leurs prévisions et leurs empreintes. Le verrouillage du plan est vérifié par son SHA-256 avant et après reprise et correction tardive.

L’écart absolu maximal de pression aval nominale vaut 67,412 Pa, le profil périodique de débit retrouve exactement la référence et le résidu massique absolu maximal vaut 4,43 × 10⁻⁹ kg. Les 15 premiers franchissements nominaux confirmés coïncident avec la minute du témoin. Les 20 fenêtres de pointe donnent un franchissement plus tôt que leur pendant nominal ou en révèlent un dans l’horizon court. Dans la dernière exécution Docker à trois CPU, les cycles des parcours ordinaires et avec correction restent sous 232 ms avec publication, pour un seuil de 500 ms. L’initialisation de la reprise à froid dure 1,23 s. Un budget volontairement réduit à 20 ms interrompt une résolution réelle et l’audit contrôle l’absence de publication des échantillons de la variante interrompue. Le fichier provisoire incomplet de la panne simulée est ignoré.

Le rejeu D02 indépendant retrouve une erreur absolue moyenne aval de 35,532 Pa pour la fenêtre causale, contre 110,427 Pa pour la persistance sur 4 191 points communs, avec une reprise exacte. Les séquences d’anticipation et la mesure de durée restent propres à ce banc.

## Rejouer

Dans un conteneur GazFlow hors ligne, monter le dépôt sous `/app`, le registre Cargo local et un répertoire cible dédié. Les commandes suivantes s’exécutent dans `/app/back`. Les répertoires `/app/preuves-d02` et `/app/preuves-d04` doivent être libres.

```bash
cargo test --offline --locked -j 3 -p gazflow-study
cargo build --offline --locked -j 3 -p gazflow-study --example estimate_d02 --example anticipate_d04
"$CARGO_TARGET_DIR/debug/examples/estimate_d02" prepare /app/preuves-d02
python3 /app/scripts/anticipation-d04/audit.py \
  "$CARGO_TARGET_DIR/debug/examples/anticipate_d04" \
  /app/docs/testing/anticipation-d04-protocole.json \
  /app/preuves-d02/observations.json /app/preuves-d02/truth.json /app/preuves-d04
```

L’exemple `anticipate_d04 OBSERVATIONS JOURNAL FIN_UTC_MS [REPRISE_UTC_MS]` lit seulement l’archive des observations. L’audit exécute les parcours continu, interrompu, repris et relancé. Il vérifie l’effet d’une correction tardive et d’une observation future, la sauvegarde du plan approuvé et une expiration forcée du budget. La comparaison à `truth.json` s’effectue après génération des rapports.
