# Recette B08 de l’éditeur réseau

La page Études propose l’onglet **Éditer** pour modifier un brouillon du réseau sélectionné. Les commandes de création, de branchement, de séparation et d’annulation s’appliquent à ce brouillon. Une révision rouverte devient un brouillon. Le réseau courant change à l’enregistrement, avec l’empreinte `base_sha256` de la version de départ.

Dans l’éditeur, **Schéma** dispose les nœuds selon leur topologie et **Coordonnées** place les nœuds renseignés sur une grille longitude/latitude. Le fond Cesium est disponible dans l’onglet **Carte**. Les nœuds sans coordonnées restent accessibles dans le schéma et l’inspecteur. La séparation d’une conduite conserve l’identifiant amont, distribue la longueur entre les tronçons et conserve les données de calcul des deux côtés. Les coordonnées du nouveau nœud sont interpolées lorsque les deux extrémités en possèdent.

Le diagnostic repère les composantes, les extrémités manquantes et l’absence de nœud choisi comme référence de pression. Le choix de référence graphique sert au contrôle topologique du brouillon. Les conditions aux limites des calculs sont saisies dans leur formulaire. Pour les pressions du réseau, le passage entre bar absolus et Pascals absolus conserve les valeurs en SI lors de l’enregistrement.

## Révisions et reprise

SQLite conserve les documents complets et leurs métadonnées d’import pour chaque révision créée. Les réseaux installés et rejoués conservent leur état initial dans l’historique à partir de leur premier enregistrement. L’API expose l’historique par pages de 100 et le document associé à chaque identifiant de révision. Deux imports avec la même topologie et des métadonnées différentes peuvent avoir la même empreinte réseau et des identifiants de révision distincts. Un import de la topologie initiale d’un réseau édité reçoit un autre identifiant de réseau et préserve le réseau édité.

L’éditeur démarre avec la révision courante et permet de comparer le brouillon à une révision serveur. Les métadonnées d’import restent consultables sur la révision d’origine. La réouverture charge la topologie et les attributs de cette révision. Les nominations sont consultables par l’identifiant avec lequel elles ont été importées. Le navigateur conserve aussi jusqu’à huit copies observées, avec un budget partagé d’un million de caractères.

## Exécution

Lancer un front et une API v2 de recette avec une base SQLite jetable, puis utiliser la commande ci-dessous.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-b08-browser.cjs
```

Le script importe un réseau de deux nœuds, ajoute un troisième nœud et branche une conduite et une station. Il vérifie le diagnostic avant raccordement, deux rejets de borne, la conversion bar absolu / Pa absolu, la séparation annulée, les coordonnées et attributs enregistrés, puis la comparaison et la réouverture de la révision d’import. Il efface ensuite les copies locales et répète la comparaison et la réouverture depuis SQLite. Il contrôle l’empreinte du réseau courant après les deux réouvertures.

Avec `GAZFLOW_R01=1`, ce même parcours commence dans **Importer un réseau → Tables CSV**. Deux imports distincts signalent une borne minimale sans unité et une borne maximale en barg. Après correction des en-têtes, le navigateur importe le témoin synthétique et poursuit dans **Carte et révisions**. La conduite ajoutée est ensuite modifiée avec un aller-retour entre bar absolus et Pascals absolus. La recette rouvre les révisions d’origine et modifiée, exporte les tables SI et réimporte leur contenu par le même formulaire pour vérifier les objets et attributs. En mode protégé, fournir une identité Édition de recette dans `GAZFLOW_D06_EDITOR_TOKEN`. La recette GasLib-39 des six minima reste distincte.

Les tests Rust du serveur couvrent en plus la migration d’une base avec archives d’études, le rollback d’un import dont la nomination échoue, la pagination, les conflits entre deux instances SQLite, la réouverture après redémarrage du dépôt et la conservation d’un réseau installé après son premier enregistrement.
