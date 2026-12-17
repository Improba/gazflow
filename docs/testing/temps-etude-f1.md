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
