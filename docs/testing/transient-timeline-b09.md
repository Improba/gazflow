# Recette B09 de la chronologie transitoire

Sur la page **Étude transitoire**, choisir un réseau et un nœud à pression imposée. L’option **Journée gazière datée** demande la date, l’heure locale de début et le fuseau IANA. La fin est définie par la même heure locale le lendemain. Lorsqu’une heure est répétée, choisir son décalage UTC. Une heure absente doit être corrigée. Le formulaire transmet la durée physique et les instants en secondes écoulées.

L’éditeur **Chronologie des manœuvres** permet de programmer l’ouverture ou la fermeture d’un organe, une consigne de régulation ou un Cv effectif selon l’ouvrage. Un déclenchement conditionnel surveille une pression nodale absolue ou le débit massique à l’entrée d’un ouvrage. Il possède un sens de franchissement, une tolérance temporelle et, si nécessaire, un réarmement et un délai d’action. Les commandes de station arrêt et dérivation sont disponibles pour les déclenchements conditionnels. Pour isoler une conduite en conservant son stock, utiliser un organe distinct.

Les profils acceptent les paliers ou les rampes linéaires sur une pression absolue ou un débit massique signé. Le premier point fixe la valeur initiale. La masse prescrite est l’intégrale du profil sur le temps physique, en kg. Les recettes d’injection définissent des fractions molaires et restent actives jusqu’à la recette suivante sur la même source. Sans modèle avancé, elles sélectionnent la qualité GERG-2008 avec une composition de référence méthane et des bases de combustion et de comptage à 15 °C.

## Origine archivée

`calendar_origin` transmet l’origine UTC et la provenance déclarées. Le serveur les inscrit sous `start_utc` et `source` dans le dossier `gazflow-study/v1` et les restitue dans le résultat JSON lorsque l’appel les fournit. Elles restent en dehors de la requête normalisée et de l’empreinte de calcul. Lors d’un rejeu ZIP, le résultat JSON reprend l’origine du scénario archivé, y compris celle fixée automatiquement à la publication.

## Vérification

Démarrer un front et une API v2 de recette avec une base jetable, puis utiliser la commande ci-dessous.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-b09-browser.cjs
```

Le témoin synthétique comporte une conduite d’alimentation et une courte branche de stockage isolable par une vanne montée en parallèle de sa conduite. Le soutirage constant de 5 kg/s prescrit 414 000 kg pendant la journée de 23 h et 450 000 kg pendant celle de 25 h. Le test vérifie l’heure absente du printemps, les deux occurrences de 02 h 30 en automne, la durée et les commandes transmises. La pression amont passe de 50 à 49 bar absolus en 400 s. Le franchissement de 49,5 bar absolus est attendu à 200 s et la fermeture suit le délai déclaré de 50 s. Ce témoin contrôle l’interface et la transmission du scénario. Le contrôle numérique indépendant des intervalles non résolus est traité dans B04.
