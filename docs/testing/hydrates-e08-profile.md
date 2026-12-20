# Relire un profil d’hydrates R23

Le [profil d’exemple](../science/validation/hydrates-e08/profil.json) couvre les 20 km de la conduite orientée `pipe` à l’instant du 15 janvier 2026 à 12 h UTC. L’ouverture locale contrôle les champs du rapport et la couverture de chaque conduite par au plus 1 000 tronçons cumulés. Elle restitue les états et la provenance déclarés dans le fichier. [Hypothèses du diagnostic](../science/model/hydrates-e08.md)

1. Dans **Dossiers → Archives d’étude**, joindre `profil.json` à **Lire un fichier JSON GazFlow**. Le titre **Eau libre et hydrates · R23** reçoit le focus.
2. Relever un tronçon où les hydrates sont possibles, quatre indéterminés et un au-dessus de la frontière. À 4 000 m, la condensation est possible et le verdict sur les hydrates est indéterminé. De 17 000 à 20 000 m, les deux mesures sont indisponibles.
3. Choisir **Hydrates indéterminés** dans **État des hydrates**. Retrouver les quatre motifs déclarés. Ouvrir **Provenance déclarée**, puis télécharger l’original.
4. Répéter à 390 pixels de large et atteindre le filtre au clavier. Dans une copie du JSON, avancer la deuxième borne `from_m` d’un mètre. Ouvrir cette copie et vérifier que le panneau cède la place à un message d’incohérence.

```bash
docker compose run --rm --no-deps front npm test -- src/utils/hydratesProfile.spec.ts
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 node scripts/test-hydrates-e08-browser.cjs
```

Lancer le scénario dans l’environnement de recette Playwright avec Chromium et l’application déjà démarrée. `PLAYWRIGHT_MODULE` permet de fournir le chemin du module Playwright. Sur une instance protégée, fournir le jeton de recette par `GAZFLOW_HYDRATES_TOKEN`. Si nécessaire, `GAZFLOW_HYDRATES_PROFILE` permet de donner le chemin du fichier d’exemple. Le scénario vérifie aussi la pagination, le filtre par conduite, l’absence d’envoi du rapport à l’API et l’identité des octets téléchargés.
