# Déployer GazFlow

| Besoin | Dossier | Résultat |
|---|---|---|
| Un poste d'ingénieur, sans Docker ni serveur | [desktop](desktop/) | Installateur Windows, paquet `.deb` ou AppImage |
| Un serveur partagé | [web](web/) | Une image Docker qui sert le moteur et l'interface |
| Développer | [docker-compose.yml](../docker-compose.yml) à la racine | Rechargement à chaud, voir le [démarrage](../docs/quickstart.md) |

Les trois utilisent le même moteur, avec IPOPT, et la même interface.

## Nombre de threads

Par défaut, GazFlow utilise tous les threads de la machine **sauf deux**. Une
machine à un, deux ou trois threads garde un thread de calcul.

- **Bureau** : menu Réglages, « Puissance de calcul ». Le moteur redémarre.
- **Web** : `GAZFLOW_MAX_THREADS` dans `.env`, puis `docker compose up -d`.
  Une valeur vide suit la règle par défaut. Une valeur supérieure à la machine
  est ramenée à ses threads. Une valeur invalide suspend les calculs et
  l'explique dans le journal.

Un quota Docker (`--cpus`) compte comme la taille de la machine. Le maximum
porte sur les calculs. Quelques threads d'attente réseau s'y ajoutent sans
charge notable. IPOPT et l'algèbre linéaire restent à un thread, pour des
résultats reproductibles. Voir le [budget CPU](../docs/testing/cpu-budget.md).

Un maximum plus élevé accélère peu une étude isolée. Le moteur exécute les
appels à IPOPT l'un après l'autre, et seules certaines parties, comme les
indisponibilités N-1, se répartissent. Mesure du 23 décembre 2026, réseau maillé
synthétique de 144 nœuds, machine de 22 threads partagée avec d'autres calculs :

| Étude N-1 | 1 thread | 4 threads | 20 threads |
|---|---|---|---|
| 200 cas, commandes figées | 7,5 s | 5,6 s | 5,0 s |
| 24 cas, commandes réajustées par IPOPT | 20,8 s | 20,9 s | 16,0 s |

## Serveur web

```bash
cd deployment/web
cp .env.example .env
docker compose up -d --build
```

L'interface répond sur <http://127.0.0.1:3001>. Les réseaux et les études sont
dans le volume `data`, monté sur `/data`. Pour ouvrir le service à d'autres
postes, le placer derrière un proxy HTTPS et activer le
[contrôle d'accès](../docs/testing/access-and-restore-d06.md). Sans lui, toute
personne qui atteint le port lit et modifie les études.

### Origines et noms d'hôte

L'interface appelle l'API depuis sa propre origine. Le serveur n'accorde aucune
permission CORS par défaut. Sans contrôle d'accès, il refuse aussi, en 403 :

- un en-tête `Host` autre que `localhost`, `127.0.0.1`, `[::1]` ou un nom de
  `GAZFLOW_ALLOWED_HOSTS`. Une page hostile ne peut donc pas viser le port local
  sous son propre nom de domaine (rebinding DNS) ;
- une requête dont l'en-tête `Origin` désigne un autre site, y compris un
  formulaire d'import ou un WebSocket. Le navigateur de l'ingénieur ne peut plus
  servir de relais à une page ouverte en même temps.

Les scripts et `curl` n'envoient pas `Origin` et restent admis. En mode protégé,
le jeton suffit et ces deux contrôles ne s'appliquent pas.

| Variable | Défaut | Rôle |
|---|---|---|
| `GAZFLOW_ALLOWED_HOSTS` | vide | Noms d'hôte admis en plus de la boucle locale, séparés par des virgules, sans schéma ni port. Nécessaire pour une instance sans contrôle d'accès atteinte sous un autre nom, par exemple via un proxy qui conserve `Host` |
| `GAZFLOW_CORS_ORIGINS` | vide | Origines exactes (`https://outil.exemple.fr`) autorisées à appeler l'API depuis une autre page. `*` est refusé |

Le [compose de développement](../docker-compose.yml) publie les ports 3001 et
9000 sur `127.0.0.1` et règle `GAZFLOW_ALLOWED_HOSTS=back`, car le proxy du
front réécrit `Host` en `back:3001`. `GAZFLOW_BACK_LISTEN` et
`GAZFLOW_FRONT_LISTEN` dans un `.env` à la racine ouvrent ces ports au réseau,
par exemple `0.0.0.0:9000`. Ouvrir alors l'interface sous l'adresse du poste
demande aussi `GAZFLOW_ALLOWED_HOSTS=back,192.168.1.10` (adresse à adapter).

### Taille des calculs

Une étude est refusée en 400, avant toute allocation, au-delà de 2 000 000
mailles (`GAZFLOW_MAX_CELLS`), de 31 jours simulés (`GAZFLOW_MAX_DURATION_S`, en
secondes) ou de 2 000 000 pas d'au plus `step_control.max_seconds`
(`GAZFLOW_MAX_STEPS`). Le plus gros cas du dépôt, GasLib-4197, reste à moins de
400 000 mailles. Ces limites protègent la mémoire du serveur et ses créneaux de
calcul. Une valeur vide garde le défaut, une valeur invalide empêche le
démarrage. Le corps d'une requête de calcul ou d'une révision de réseau est
limité à 32 Mio, celui d'un import ou d'un dossier à 64 Mio. Voir
l'[API v2](../docs/architecture/api-v2.md#origines-limites-et-erreurs).

### Base SQLite

La migration 6 ajoute à `v2_runs` le statut, la version du modèle et l'empreinte
du réseau de chaque calcul, remplis à l'enregistrement. La liste des calculs ne
relit plus les résultats complets. Les calculs antérieurs ne sont pas réécrits :
leur liste reste lue dans le résultat, et la migration est immédiate quelle que
soit la taille de la base. Un binaire antérieur refuse une base migrée ; garder
une [sauvegarde](../docs/testing/access-and-restore-d06.md) avant la mise à jour
pour pouvoir revenir en arrière. Le serveur reste utilisable si une requête
échoue brutalement pendant un accès à la base : la transaction interrompue est
annulée et le verrou récupéré.

## Application de bureau

Une fenêtre [Tauri](../desktop/) lance le moteur du serveur sur l'interface
locale et affiche l'interface web. Le code propre au bureau se limite à
[desktop](../desktop/), à
[desktop.ts](../front/src/services/desktop.ts) et à la page
[Réglages](../front/src/pages/DesktopSettingsPage.vue).

- Le moteur écoute uniquement sur `127.0.0.1` et refuse toute requête sans le
  secret tiré au hasard à chaque ouverture. Les autres comptes du poste et les
  pages d'un navigateur n'accèdent pas aux études. Les contrôles de `Host` et
  d'`Origin` du serveur web s'appliquent aussi : la fenêtre utilise
  `127.0.0.1` et sa propre origine.
- Il s'arrête avec la fenêtre. Un calcul de la file reprend à la réouverture.
- Le fond de carte OpenStreetMap vient d'Internet : les coordonnées de la zone
  affichée partent alors vers ce service. Le reste fonctionne hors ligne.

| | Linux | Windows |
|---|---|---|
| Études et réseaux | `~/.local/share/fr.improba.gazflow/donnees` | `%LOCALAPPDATA%\fr.improba.gazflow\donnees` |
| Journal du moteur | `~/.local/share/fr.improba.gazflow/logs` | `%LOCALAPPDATA%\fr.improba.gazflow\logs` |

La désinstallation conserve ces dossiers.

### Construire

Linux, avec Docker seulement :

```bash
./deployment/desktop/build-linux.sh
./deployment/desktop/test-linux.sh
```

Le résultat est dans `desktop/dist/`. Il demande Ubuntu 22.04, Debian 12 ou une
version plus récente. Le second script installe le `.deb` sur trois systèmes
vierges et pilote l'application.

Windows demande deux étapes. IPOPT se compile sous Linux avec Docker, à partir
des sources de la version web :

```bash
docker build -f deployment/desktop/ipopt-windows.Dockerfile -o desktop/work/ipopt deployment/desktop
```

L'installateur se construit ensuite sous Windows, avec Python, Node 20, rustup
et les outils MSVC : `python deployment/desktop/build.py`. Le
[workflow](../.github/workflows/desktop.yml) le fait sur une machine de GitHub,
installe l'application et la pilote.

### IPOPT et licences

| | IPOPT | Solveur linéaire | Algèbre |
|---|---|---|---|
| Web | 3.11.9 | MUMPS 5.5.1, Scotch | BLAS et LAPACK de référence |
| Linux | 3.11.9 | MUMPS 5.4.1, Scotch | BLAS et LAPACK de référence |
| Windows | 3.11.9, [compilé pour Windows](desktop/ipopt-windows.Dockerfile) | MUMPS 5.4.1, PORD | BLAS et LAPACK de référence |

La version d'IPOPT est la même partout. Avec la 3.14.20, la recherche ne trouve
pas un point que la 3.11.9 trouve
(`passing_check_valve_has_a_relaxed_nlp_path_and_an_exact_replay`). La bibliothèque
Windows reprend aussi des fonctions `exp`, `log` et `pow` équivalentes à celles
de Linux : celles du compilateur, différentes au dernier chiffre, déplaçaient un
point à débit nul. Rejouer
`nova_nlp`, `nova_search` et `nova_verify` avant tout changement de version. Les
dernières décimales peuvent varier d'un système à l'autre. Tout point trouvé
par IPOPT est rejoué par le moteur hydraulique avant d'être déclaré vérifié.

L'import de shapefiles, GeoJSON et CSV utilise Python et pyproj. Le `.deb` les
demande au système. L'installateur Windows contient ses
[versions épinglées](desktop/python-windows.json). L'AppImage utilise le Python
du système et demande `python3-pyproj` pour ce seul import.

IPOPT (EPL) et MUMPS (CeCILL-C) autorisent la redistribution dans un produit
commercial, à condition de joindre leur licence et d'indiquer où trouver leur
code source. Les solveurs HSL et Intel MKL, soumis à d'autres conditions, sont
absents. L'installateur place tous les textes dans `licences/`, ouvert depuis
Réglages. Ce relevé technique ne remplace pas une relecture juridique avant
une vente.

### Signature Windows

L'installateur n'est pas signé. Windows affiche donc « Éditeur inconnu » et le
service informatique d'une entreprise peut le bloquer. Il faut un certificat de
signature de code au nom d'Improba, à déclarer ensuite dans la section
`bundle.windows` de [tauri.conf.json](../desktop/tauri.conf.json).
