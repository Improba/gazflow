# R15 · Relever un primaire perdu en cours de transfert

Chaque lot confirmé par l’[outil de continuité GFS2](../../../scripts/reprise54/continuite.py)
est relisible depuis le volume distant. La relève part du dernier repère
publié, même si la série tourne encore. Dans la [reprise 50](../reprise50/README.md),
la marque unique était publiée à la fin de la série.

## Conserver un préfixe et changer de producteur

Le volume distant doit survivre à la perte de l’un des sites. Les deux
sites utilisent le même état et le même verrou. Le volume fournit les
garanties POSIX nécessaires pour `flock`, le renommage atomique, la visibilité
cohérente des fichiers et la persistance de `fsync` sur les fichiers et les
répertoires. Le répertoire est réservé à cet outil et aux opérateurs de
confiance. Une seule série GFS2 et deux sites nommés lui correspondent.
Garder son état de contrôle à jour en cas de restauration du volume.

Préparer le volume distant vide, deux répertoires de travail privés et le
parent de la destination de relève. Le primaire reçoit la requête GFS2 par
un chemin distinct du volume. Les arguments d’`avancer` sont des nombres
cumulés d’actions pour cette requête.

```bash
outil=scripts/reprise54/continuite.py
binaire=/outil/gazflow-back
distant=/montage-distant/service

python3 -B "$outil" initialiser /entrees/requete.json \
  --distant "$distant" --travail /primaire/travail --binaire "$binaire"
python3 -B "$outil" avancer --site primaire 24 \
  --distant "$distant" --travail /primaire/travail --binaire "$binaire"

python3 -B "$outil" promouvoir \
  --distant "$distant" --travail /secours/travail --binaire "$binaire"
python3 -B "$outil" restaurer /secours/releve24 \
  --distant "$distant" --binaire "$binaire"
python3 -B "$outil" avancer --site secours 26 \
  --distant "$distant" --travail /secours/travail --binaire "$binaire"
```

Le moteur part d’une copie de travail privée du dernier repère, vérifie
les rapports et ajoute les actions demandées. Après une nouvelle validation
de leur séquence et de leur tête, l’outil écrit et synchronise la copie
complète sur le volume distant. Il renomme ensuite le repère et synchronise
son répertoire. La réponse JSON et ses compteurs durables sont émis après
ce dernier appel. Si la réponse se perd, relancer la même coupure
tant qu’elle désigne le dernier préfixe. Si un autre lot l’a dépassée,
`restaurer` vers une cible neuve permet de lire la dernière confirmation.
Un objet incomplet ou encore dépourvu de repère reste hors de la relève.

Le choix du site actif figure dans le même état que le repère. La
promotion manuelle vérifie le journal distant et utilise le même verrou
que l’avance. Les commandes du primaire reviennent en refus après promotion.
Répéter la promotion conserve le même site actif et la même tête. Le passage
vers le secours est à sens unique pour ce volume. La cible restaurée
contient la seule coupure confirmée. Pour la relire localement, passer son
nombre d’actions à `replay-shift`. Pour poursuivre avec des confirmations
distantes, utiliser `avancer` sur le site actif.

## Exercice sur stockage isolé

Le scénario `backup` de [Surveillance 42](../surveillance42/README.md) fournit
30 cycles et 62 actions. Le primaire confirme plusieurs préfixes avant
la coupure. La douzième réception intervient à l’action 24. Sa
retransmission et son acquittement arrivent aux actions 25 et 26.

| Échec injecté | Résultat attendu au secours |
|---|---|
| Arrêt après synchronisation de la marque 24, avant envoi de la réponse | Le même appel retrouve la même tête, 12 reçus et 11 acquittements |
| Arrêt au milieu du transfert de la copie 26 | Le préfixe confirmé reste à 24 |
| Arrêt après synchronisation de la copie 26, avant la marque | La copie 26 existe, le préfixe confirmé reste à 24 |
| Montage du volume distant en lecture seule | L’avance échoue et n’émet aucun accusé |
| Perte définitive du répertoire primaire du banc | Le secours reprend à 24, termine à 62 et conserve la première date du douzième reçu |
| Retour d’un primaire et requête du secours avant promotion | Le verrou et l’état partagés autorisent seulement le site actif |
| Deux demandes concurrentes de l’action 25 | Une seule copie publiée, deux réponses identiques |

Après les arrêts du primaire, le banc supprime son répertoire de travail.
Le conteneur de relève monte le volume distant et sa propre destination,
sans accès à la source ni aux résultats attendus. Il vérifie aussi le refus
du repère absent, d’une copie absente ou altérée, d’une coupure antérieure
et d’une cible déjà publiée. Un troisième conteneur relit ensuite la
destination à 62 actions avec le moteur seul. Le conteneur d’audit compare
les résultats aux témoins gardés séparément. Il vérifie les empreintes des
12 reçus déjà confirmés et des 30 reçus au redémarrage du secours. Pour les
nouveaux calculs, il compare aussi les dates, décisions et mesures au témoin
primaire. Le temps de calcul entre dans l’empreinte des rapports recalculés.

## Résultats

Le secours retrouve **24 actions confirmées sur 24**, 12 reçus exacts et
11 acquittements au dernier repère. La douzième réception garde sa date
initiale, 87 067 000 ms UTC. Le secours répète les actions 25 et 26,
retrouve la tête primaire enregistrée à 26 et acquitte ce reçu une seule
fois. Il termine à 62 actions avec **30 reçus uniques en ordre et 30
acquittements**. Les 30 reçus du secours sont identiques après redémarrage
indépendant du moteur.

| Mesure sur stockage local | Résultat |
|---|---:|
| Promotion après perte du primaire | 71,15 ms |
| Restauration du préfixe confirmé | 83,37 ms de médiane sur cinq passages |
| Avance de 26 à 62 actions | 454,59 ms |
| Redémarrage hors volume distant à 62 actions | 50,33 ms |
| Copie à 24 actions, requête comprise | 178 023 octets |
| Huit copies publiées, requêtes comprises | 1 407 800 octets |

Le banc utilise le binaire en profil développement avec `nlp-ipopt`
et un quota de deux CPU Docker sans affinité. Les durées incluent
l’exécution de la commande et la synchronisation quand elle publie
une copie ou une marque. [Mesures et refus observés](resultats.json).

## Refaire l’essai

Depuis la racine du dépôt, après la [préparation de Docker](../../quickstart.md),
construire le binaire et le scénario en conteneur. La recette crée son
propre espace temporaire et supprime uniquement le répertoire primaire
qu’elle vient de créer. Le chemin de sortie est affiché avant l’essai.

```bash
sortie=$(mktemp -d)
docker compose -p gazsim build back
docker compose -p gazsim run --rm --no-deps -T -v "$sortie:/out" back sh -ec '
  cargo build --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
  cargo build --locked -p gazflow-study --example surveillance42
  cp target/debug/gazflow-back /out/gazflow-back
  target/debug/examples/surveillance42 backup > /out/backup.json
'
bash docs/testing/reprise54/recette.sh "$sortie/gazflow-back" "$sortie/backup.json"
```

## Portée

Le banc utilise des processus et montages isolés sur le même hôte. Les
commandes restent hors réseau. Les arrêts brusques éprouvent les frontières
de publication du processus. Les latences réseau, partitions, arrêts
électriques, retours d’un volume restauré et pertes corrélées de sites
restent à mesurer sur une plateforme séparée. Le choix du site actif est
une barrière pour les commandes coopérantes qui accèdent à la même version
du volume. Les droits d’accès et la résistance à deux copies divergentes du
volume relèvent du déploiement.

Le stockage contient les octets complets de la requête GFS2. La source
synthétique est séparée du journal, et les mesures de la série sont
connues à l’avance. La collecte de nouvelles mesures en direct, les
changements de cartographie et un collecteur tiers restent à exercer.
Les réceptions et acquittements du moteur sont simulés. Le délai de
publication du repère mesure la durabilité du journal, et les dates
synthétiques des reçus mesurent les événements de la série.

L’option choisie retransfère et revérifie une copie complète par lot.
Les versions et les fichiers temporaires interrompus occupent de la place
sur le volume. Les conserver dans un volume dédié et dimensionner la
fréquence des lots, la rétention et l’espace avant un exercice en charge.
Une marque absente sur un volume déjà utilisé impose de récupérer l’état
de confiance. La qualification multisite et la parité SIMONE restent ouvertes.
