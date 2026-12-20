# Triangle d’Osiadacz, comparaison graphique exploratoire

Protocole arrêté avant simulation sur la révision `c13a0a3`. La seule
entrée du calcul est [reference-input.json](reference-input.json). Voir
[la fiche des données](README.md) et [Pambour et al., §4.1](https://pure.rug.nl/ws/files/38988366/An_integrated_transient_model_for_simulating_the_operation_of_natural_gas_transport_systems.pdf#page=12).
Le programme ne lit aucune valeur graphique et n’ajuste aucun paramètre.
Le cas garde son statut V4 partiel.

## Choix fixés

- Cas principal, Papay direct, Colebrook-White, efficacité 1, une maille par
  conduite et pas de 180 s. Le gaz est homogène à 278 K et sa viscosité
  constante de 10⁻⁵ Pa·s. Les équations de GazFlow conservent le stockage,
  sans inertie locale ni convection dans la quantité de mouvement.
- La composition, les constantes pseudo-critiques et la masse volumique
  standard ne sont pas publiées dans la fiche de ce cas. On interprète la
  densité relative de 0,6 comme le rapport idéal des masses molaires, avec
  28,96546 g/mol pour l’air selon `gas/calorific.rs`. L’EOS reçoit cette masse
  molaire et les paramètres de test de `gazflow-core/tests/gas_validation.rs`,
  soit 4,6 MPa, 190 K et 2 200 J/(kg·K) pour la capacité thermique idéale.
  Ces constantes sont des hypothèses. La composition auxiliaire de l’API,
  méthane pur, n’intervient ni dans Papay à masse molaire fixée ni dans la
  viscosité imposée. L’EOS calcule aussi la masse volumique à 101 325 Pa
  et 273,15 K. Le choix du frottement et l’efficacité ne sont pas connus
  pour la simulation de référence.
- Départ stationnaire propre à chaque grille, pression de 50 bar absolus en
  1, soutirages positifs de la fiche convertis en injections massiques
  négatives. Interpolation linéaire entre les cinq horaires de la fiche.
  Intégration TR-BDF2 à pas imposé, tolérances par défaut de GazFlow.
- Pour chaque loi, couples (tronçons par conduite, pas en s) fixés à
  (1, 180), (1, 90), (10, 180), (20, 180) et (20, 90).
  Seconde loi de sensibilité, Darcy constant de 0,012 attribué à Osiadacz.
  Elle ne constitue pas un réglage de SIMONE. Comparer les maillages à pas
  égal et les pas à maillage égal. Conserver tous les résultats, y compris
  les désaccords. L’incertitude de lecture des débits de ±0,3 Sm³/s reste
  distincte des critères de convergence du solveur.

## Sortie

Chaque tronçon est une conduite à une maille. Les nœuds auxiliaires
n’imposent ni pression ni débit. Cela conserve la fermeture sans inertie
lors des raffinements. Les débits signés suivent les orientations 1 vers 3,
1 vers 2 et 2 vers 3. La moyenne spatiale de chaque conduite additionne
les demi-sommes des débits aux deux extrémités de ses tronçons de même
longueur et divise par leur nombre. Le débit entrant est la somme des
deux débits amont, contrôlée contre l’injection au nœud 1. Les volumes
utilisent tous la même masse volumique standard.

Le programme écrit dix lignes JSON, une par combinaison. Les 49 observations
de chaque ligne couvrent 0 à 24 h par demi-heure, état initial compris.
`linepack_msm3` est le stock total en millions de Sm³, `linepack_kg` la
masse et `balance_kg` le défaut de conservation cumulé signé à la date.
`max_balance_kg` couvre tous les pas acceptés. Les pressions sont absolues.

Dans le conteneur backend, depuis le répertoire `back`, avec le dossier
documentaire monté ou un chemin d’entrée équivalent, utiliser un fil.

```sh
export RAYON_NUM_THREADS=1 OMP_NUM_THREADS=1
cargo test --locked --release -p gazflow-core --example simone_triangle
cargo run --locked --release -p gazflow-core --example simone_triangle -- \
  ../docs/science/validation/transient/osiadacz_triangle/reference-input.json > triangle.jsonl
```
