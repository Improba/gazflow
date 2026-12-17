# F1 · Délai du parcours de bureau d’études

## Protocole fixé le 17 décembre 2026 avant le premier essai

Quel délai observe un ingénieur qui ouvre successivement les profils nominal, pointe et indisponibilité, lance les calculs, télécharge chaque dossier et en vérifie le rejeu ? Le premier parcours mesuré couvre GasLib-11, 40 et 135. Les neuf cas sont ceux de la [journée active](../science/validation/transient/b14/journee.md). Les débits et commandes sont des hypothèses d’étude. Chaque calcul part de son propre équilibre. Un rejet ou un arrêt reste dans le rapport.

Les seuils sont des objectifs internes provisoires pour un essai hors ligne sur poste partagé. Ils restent à confronter à un utilisateur. Le chronomètre part avant l’ouverture de la page, après démarrage des services, avec les fichiers et réseaux déjà disponibles. Il s’arrête après vérification des trois dossiers rejoués pour un réseau. Le temps de préparation des données et la réflexion de l’ingénieur sont exclus. Un second processus avec une base initialement vierge contrôle chaque ZIP. On rapporte son coût séparément.

| Mesure | Cible par essai |
|---|---:|
| Du clic de calcul à la présentation du résultat, par variante | 60 s au plus |
| Calcul, récupération du dossier, rejeu dans le navigateur et comparaison, trois variantes d’un même réseau | 360 s au plus |
| Rejeu d’un dossier par le second service, hors budget précédent | 60 s au plus |

Le plafond commun est de quatre processeurs, dont deux pour les services et deux pour le navigateur, le proxy et les contrôles. Les services n’effectuent jamais deux simulations simultanées. Construire le moteur en profil release, employer le même binaire sur les deux bases et relever sa version. Le témoin sans deuxième service ou avec une étude avortée ne conclut pas au respect des délais. Pour un parcours complet il faut également que l’ensemble des refus et écarts physiques du [banc B14](../science/validation/transient/b14/journee.md) soit examiné, y compris les marges négatives et le stock final.

Il s’agit d’observations de bout en bout sur un scénario fixé. Il faudra répéter les mesures pour évaluer leur dispersion. Le seuil distinct de deux secondes concerne exclusivement l’intégration hydraulique du témoin D14 avec ses propres hypothèses. Aucune durée de référence de SIMONE n’est disponible pour ces parcours.

## Rapprocher les neuf parcours du banc

Conserver le fichier original, les deux journaux Rust sur les mêmes cas et
la sortie complète de `scripts/test-b14-browser.cjs` avec le second service
configuré. Utiliser uniquement des commandes terminées et distinguer un
refus d’étude d’une interruption de la campagne. Depuis la racine du dépôt,
exécuter la commande suivante.

```bash
python3 -B docs/science/validation/transient/b14/f1_report.py \
  "$GAZFLOW_B14_FILE" "$PREMIER_PASSAGE" "$REJEU" "$NAVIGATEUR" > rapport-f1.json
```

Le lecteur recalcule les seuils à partir des durées observées, vérifie les
identifiants distincts sur chaque base et exige l’empreinte de chaque ZIP
y compris pour une étude refusée. Le navigateur compare les requêtes au
fichier chargé puis les résultats aux deux rejeux, pas par pas. Le lecteur
rapproche le réseau, le réglage s’il existe, le statut, l’équilibre, le
nombre de pas, l’horizon et le dernier stock du calcul Rust. La tolérance de
rapprochement du stock reprend celle de fermeture du contrôle B14. Le bilan
signé conserve sa propre limite de 10⁻⁷ kg. Les deux journaux du banc
doivent coïncider hors durées. Les empreintes identifient les fichiers et
ne certifient pas l’origine de leurs déclarations.

Le code 2 signale un dossier incomplet ou incohérent. Le code 1 accompagne
un rapport comportant au moins un refus, un écart ou un délai dépassé.
Le code 0 demande les neuf résultats conformes à ces contrôles. Les
critères complémentaires de F1, notamment la revue indépendante et les
autres domaines physiques, restent à examiner séparément.

## Conserver les dossiers à remettre

Pour conserver les fichiers ZIP réellement téléchargés, indiquer un répertoire neuf et privé dans la variable d’environnement `GAZFLOW_B14_ARCHIVES` avant la recette navigateur. Le programme écrit les trois dossiers d’un réseau après la mesure. Chaque nom reprend le champ `zip_sha256` du journal, suivi de `.zip`. Un fichier existant interrompt la copie. Le rapport donne la correspondance avec le réseau, la variante et l’identifiant du calcul. Les dossiers contiennent les entrées d’étude et restent hors du dépôt.

Pour GasLib-40, la même option conserve le corps JSON de chaque export déjà reçu par le navigateur. Après chronométrage, le journal associe à chaque variante et identifiant de calcul les deux empreintes du ZIP et du résultat sur une ligne `F1-EXPORT`. Le nom du résultat utilise `export_sha256` suivi de `.json`. Le contrôle de la station peut ainsi relire les pas archivés sans solliciter de nouveau le moteur. Ces résultats contiennent des données de réseau et restent avec les ZIP dans le répertoire privé.

## Comparer le flux à l’export

Le navigateur compte les pas reçus sur le flux du calcul et compare la trame terminale à l’export HTTP de la même exécution. Le contrôle porte sur l’identité, les unités, les empreintes, le statut, le motif éventuel, la couverture, l’équilibre, le résumé et les diagnostics. Il conserve le résultat dans `terminal_matches`. Une trame manquante, dupliquée ou incohérente interdit de conclure à l’accord, y compris pour un refus sans état. Ce contrôle ne compare pas chaque valeur des trames intermédiaires. Le contrôle des deux rejeux porte sur la trajectoire publiée complète.

## Premier passage du 17 décembre 2026

Les deux services ont utilisé le même binaire en profil release avec IPOPT,
d’empreinte SHA-256 `8c40cf5c189548a45445c4eae9a0d4622e0f158e455820061040532cb4d50439`.
Il provient d’une copie d’intégration sans révision Git dans les archives.
Le fichier de consignes original porte l’empreinte
`f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512`.
Les services disposaient des mêmes deux cœurs et les contrôles et le navigateur
des deux autres. La seconde base, vierge au départ, a servi aux neuf dossiers.
Le démarrage du service, la préparation des pièces et la prise en main par
un collègue ne sont pas chronométrés.

| Réseau | Délai des trois variantes sur le premier service | Reprise la plus longue sur le second | Variantes conformes au banc |
|---|---:|---:|---:|
| GasLib-11 | 11,07 s | 2,07 s | 0 sur 3 |
| GasLib-40 | 18,60 s | 2,55 s | 3 sur 3 |
| GasLib-135 | 3,78 s | 0,31 s | 0 sur 3 |

Le délai maximal du clic à l’affichage sur le 40 vaut 3,27 s. Les trois
variantes respectent les objectifs internes sur ce passage. Les temps
observés sur le 11 et le 135 incluent des refus au départ. Un refus ne
qualifie pas le délai d’une journée complète. Le bilan signé des deux
journées terminées sur le 11 dépasse le seuil, avec un défaut de pression
supplémentaire en pointe. Le 11 en indisponibilité et les trois variantes
du 135 n’ont accepté aucun pas.

Le nombre de trames et la trame terminale concordent avec les exports pour
les neuf cas. Les deux rejeux reproduisent leurs trajectoires publiées,
y compris les refus. La comparaison au banc Rust porte sur les observables
définies plus haut. L’empreinte des seules frontières du banc ne se confond
pas avec celle des entrées de l’API, qui inclut également les conditions de
départ, la fermeture et la durée. Le contrôle complémentaire de la
[station et des sorties](../science/validation/transient/b14/station40.md)
relit les trois ZIP et exports du 40. La recette globale reste ouverte.
