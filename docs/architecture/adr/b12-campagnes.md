# B12 · Piloter les campagnes en ligne de commande

Décision du 16 décembre 2026, prise après la [recette B11](../../testing/campaigns-b11.md). Retenir un client de campagne de l’API v2 et conserver le service Rust utilisable dans un processus sans HTTP. Différer l’exécutable de calcul autonome.

## Besoin vérifié

Les deux campagnes s’exécutent sur une machine isolée du réseau, sans navigateur. Les deux nominations GasLib-11 à commandes fixées demandent six pas chacune. Le profil de demande public ODRÉ en demande 1 463 et ne publie que 24 sorties. Le serveur local gère la base et la version des réseaux, les clés d’idempotence, la relance et les blocs. Les trois résultats coïncident avec les appels synchrones. Une interruption de processus impose une attente de bail et un nouveau parcours des pas. Un deuxième point d’entrée pour le calcul ne résout pas ce coût.

Le cas utilisateur établi est de préparer des fichiers, lancer plusieurs calculs, quitter le terminal puis retrouver les résultats. Un client léger peut déposer les requêtes et lire les pages sans ouvrir le front. Le service `gazflow-study` permet de tester le calcul directement en Rust, y compris les refus de recherche sans IPOPT. La conservation de la file reste une fonction du serveur. L’échange inter-installations d’un dossier d’étude reste le parcours ZIP de l’API.

## Quand réexaminer

Réexaminer l’exécutable si un environnement de calcul interdit les sockets locales, si un ordonnanceur impose un seul processus sans service, ou si des mesures attribuent une part bloquante du coût à HTTP. Comparer alors les mêmes entrées avec le même moteur et les mêmes artefacts, sur succès, interruption et recherche sans témoin. Une mesure de temps à froid comprenant le calcul de l’empreinte du binaire ne permet pas de déduire le coût propre du réseau.
