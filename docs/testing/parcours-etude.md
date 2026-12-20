# Parcours de travail sur un réseau

Le [démarrage](../quickstart.md) indique les opérations attendues pour chaque question. Cette recette vérifie les passages entre les écrans et la lecture du résultat. Elle ne qualifie ni la fidélité physique du modèle ni l’utilisation en exploitation.

## Banc local

Utiliser une instance locale jetable avec une base neuve, le serveur compilé avec IPOPT, les réseaux GasLib-11 et GasLib-40 et les nominations installées. Garder l’API et l’application sur la même origine avec un relais local. Installer Chromium dans l’environnement de recette Playwright. Ne pas utiliser une base d’exploitation.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 node scripts/test-parcours-browser.cjs
```

Le script accepte le chemin du module Playwright dans `PLAYWRIGHT_MODULE` et un répertoire de captures facultatif dans `GAZFLOW_UX_CAPTURES`. Les fichiers de réseau restent hors du dépôt.

1. Charger la nomination du jour en G20, contrôler la demande envoyée et vérifier la présence du rejeu et de la marge aux sorties. Passer à la pointe doit signaler que le résultat affiché concerne la demande précédente.
2. Filtrer les archives puis ouvrir cette même exécution. Choisir **Simuler une journée** sous le verdict et vérifier que l’étude transitoire s’ouvre sur GasLib-11. Le lien du calcul prime sur le réseau de travail. Un lien de réseau absent doit expliquer le problème et bloquer la soumission.
3. Vérifier la saisie guidée de la capacité. Une entrée négative interdit l’envoi et l’export. La configuration d’une demande à 110 % et 60 bar absolus doit conserver un facteur de 1,1 et une pression de 6 000 000 Pa.
4. Choisir le 40 depuis les indisponibilités. Retrouver son identifiant dans le transitoire, le plan et l’accueil. Les paramètres du premier calcul restent propres à ce calcul.
5. Contrôler le menu au clavier et la largeur du contenu sur des fenêtres de 390, 1 280 et 1 440 pixels. Lors du passage de 1 280 à 390 pixels, le contenu doit immédiatement utiliser toute la largeur, y compris pendant le repli du menu. Contrôler ensuite le menu fermé, son ouverture au clavier et l’accès au dossier depuis l’en-tête.

Compléter par le [refus après réouverture d’une archive](../science/validation/transient/e06/README.md), les recettes de [lecture et validation](access-and-restore-d06.md), de [comparaison du plan](transport-plan-c10.md) et de [rejeu sur un état estimé](transport-plan-d08.md). Une revue d’usage demande à une personne de retrouver le calcul de sa collègue, la sortie limitante et l’instant affiché sur la carte sans lire le rapport JSON. Consigner ce qu’elle arrive à faire seule et les ambiguïtés rencontrées.
