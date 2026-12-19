# Recette B09 de la chronologie transitoire

Sur la page **Étude transitoire**, choisir un réseau et un nœud à pression imposée. L’option **Journée gazière datée** demande la date, l’heure locale de début et le fuseau IANA. La fin est définie par la même heure locale le lendemain. Lorsqu’une heure est répétée, choisir son décalage UTC. Une heure absente doit être corrigée. Le formulaire transmet la durée physique et les instants en secondes écoulées.

L’éditeur **Chronologie des manœuvres** permet de programmer l’ouverture ou la fermeture d’un organe, une consigne de régulation ou un Cv effectif selon l’ouvrage. Un déclenchement conditionnel surveille une pression nodale absolue ou le débit massique à l’entrée d’un ouvrage. Il possède un sens de franchissement, une tolérance temporelle et, si nécessaire, un réarmement et un délai d’action. Les commandes de station arrêt et dérivation sont disponibles pour les déclenchements conditionnels. Pour isoler une conduite en conservant son stock, utiliser un organe distinct.

Les profils acceptent les paliers ou les rampes linéaires sur une pression absolue ou un débit massique signé. Le premier point fixe la valeur initiale. La masse prescrite est l’intégrale du profil sur le temps physique, en kg. Les recettes d’injection définissent des fractions molaires et restent actives jusqu’à la recette suivante sur la même source. Sans modèle avancé, elles sélectionnent la qualité GERG-2008 avec une composition de référence méthane et des bases de combustion et de comptage à 15 °C.

## Origine archivée

`calendar_origin` transmet l’origine UTC et la provenance déclarées. Le serveur les inscrit sous `start_utc` et `source` dans le dossier `gazflow-study/v1` et les restitue dans le résultat JSON lorsque l’appel les fournit. Elles restent en dehors de la requête normalisée et de l’empreinte de calcul. Lors d’un rejeu ZIP, le résultat JSON reprend l’origine du scénario archivé, y compris celle fixée automatiquement à la publication.

## Paramétrer le modèle sans JSON

Dans **Options avancées → Paramètres physiques et numériques**, choisir **Méthane pur (G20)**, **Gaz parfait** et **Nikuradse** pour le témoin académique à une conduite de 1 600 m. Saisir 320 K, une capacité thermique cp de 1 750 J/(kg·K) et une constante spécifique R de 500 J/(kg·K). Choisir **TR-BDF2** et **Pas imposé**. Pour le premier niveau du témoin, saisir 64 mailles ou une longueur maximale de 25 m, puis 0,0625 s au pas minimal et 0,125 s au pas maximal. Les deux raffinements suivent les couples 128 mailles et 0,0625 s, puis 256 mailles et 0,03125 s. Fixer le pas minimal à la moitié du maximal pour chacun. Le rapport maximal des pas est de 2 dans ce témoin.

**Appliquer les paramètres** met à jour le JSON utilisé au calcul, en conservant les autres options. **Annuler les réglages en attente** reprend les valeurs en vigueur. Lorsque le champ de longueur est vide, le choix du maillage revient au moteur. Le nombre de mailles apparaît sur un réseau à une seule conduite. Pour une composition spécialisée ou une autre recette de gaz déjà enregistrée, le JSON reste accessible. Les résultats disponibles et l’estampille du calcul permettent de vérifier les valeurs réellement utilisées.

Lancer `node scripts/test-study-parameters-browser.cjs` sur une installation jetable pour contrôler l’application, l’annulation, le refus d’un pas incohérent et la réception des valeurs par le moteur. Utiliser `GAZFLOW_STUDY_PARAMS_TOKEN` en mode protégé avec un rôle Édition ou Administration. Les tests de fusion et de validation du formulaire se lancent avec `npm test -- src/utils/transientStudyParameters.spec.ts` dans le conteneur front.

## Vérification

Démarrer un front et une API v2 de recette avec une base jetable, puis utiliser la commande ci-dessous.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-b09-browser.cjs
```

Le témoin synthétique comporte une conduite d’alimentation et une courte branche de stockage isolable par une vanne montée en parallèle de sa conduite. Le soutirage constant de 5 kg/s prescrit 414 000 kg pendant la journée de 23 h et 450 000 kg pendant celle de 25 h. Le test vérifie l’heure absente du printemps, les deux occurrences de 02 h 30 en automne, la durée et les commandes transmises. La pression amont passe de 50 à 49 bar absolus en 400 s. Le franchissement de 49,5 bar absolus est attendu à 200 s et la fermeture suit le délai déclaré de 50 s. Ce témoin contrôle l’interface et la transmission du scénario. Le contrôle numérique indépendant des intervalles non résolus est traité dans B04.
