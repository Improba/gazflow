# Recette B10 d’analyse des résultats transitoires

Sur **Étude transitoire**, lancer un calcul ou ouvrir un résultat archivé. Le panneau **Analyse des résultats** relie l’objet et l’instant entre ses onglets. Un clic sur une contrainte sélectionne l’objet et l’instant correspondant. Lorsqu’un extremum apparaît avant réduction des sorties, sa provenance reste visible et l’interface attend une sortie détaillée à cet instant avant d’afficher ses valeurs. Les marges de station sur tous les pas acceptés reprennent les décisions et les unités du moteur B06.

- **Courbes XY** trace les couples disponibles aux seules sorties publiées. Pour le débit volumique normal, les conditions de référence suivent l’estampille.
- **Profil par chemin** montre les valeurs nodales publiées sur un chemin topologique. La distance cumule les longueurs des conduites. Les organes de longueur nulle peuvent partager une abscisse.
- **Carte temporelle** utilise les coordonnées de la révision calculée lorsqu’elles sont complètes ou une disposition topologique. Les couleurs signalent la disponibilité et les dépassements relevés sur les nœuds.
- **Table et groupes** permet de choisir les objets et colonnes. Le CSV reprend les nombres avec leur précision disponible, l’instant, l’identifiant d’exécution et l’empreinte de révision. Une cellule vide représente une donnée indisponible.
- **Trajectoire machine** trace le débit volumique réel à l’aspiration et le travail massique adiabatique des points publiés. Les caractéristiques et limites déclarées sont montrées lorsqu’elles existent sur la révision calculée. Les courbes polynomiales sont limitées à l’intervalle de débit affiché. Les marges du moteur portent les décisions de contrainte.
- **Exporter le rapport comparatif** conserve les résumés des deux variantes, les conditions de provenance disponibles et le diagnostic des événements.

L’encadrement, l’échéance et la tolérance de chaque déclenchement disponible proviennent du résultat. Le statut échantillonné borne la surveillance aux observations numériques. Un intervalle non résolu reste visible quand le calcul hydraulique converge. Les anciens résultats portent la disponibilité telle que publiée. L’analyse peut utiliser la topologie d’un dossier d’étude rejoué ou du réseau encore disponible à l’empreinte calculée.

## Exécution

Démarrer un front et une API v2 de recette avec les contrats B04 et B06, ainsi qu’une base jetable, puis utiliser la commande ci-dessous.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-b10-browser.cjs
```

Le témoin reprend une pression imposée qui décroît de 50 à 49 bar absolus en 400 s. Le franchissement de 49,5 bar absolus est attendu à 200 s. Le test ouvre un calcul hydraulique convergé dont la tolérance de localisation serrée laisse un intervalle non résolu, et un deuxième calcul dont la surveillance reste échantillonnée. Il vérifie la même restitution pour le flux et la relecture, l’absence de détail à un instant non publié, le lien entre le dépassement sur le nœud aval et le chemin, ainsi que l’identité des données entre le moteur, le CSV de la table et le rapport comparatif. La recette vérifie aussi le débit livré minimal B06 hors publication et la présence du point machine détaillé à 120 s.
