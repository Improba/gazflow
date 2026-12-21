# Essai 11, effet du frottement local et des échanges avec la paroi

Protocole exploratoire défini après lecture du [premier essai HEOS](../paroi_reelle/README.md)
et avant calcul de ces variantes. Aucun coefficient ajusté aux passages.
Conserver sa géométrie, son maillage, sa fenêtre de 171 ms et ses données.
Prendre 5,13 MPa absolus, 283,15 K et la table HEOS à 64 × 128 intervalles.

Comparer le témoin publié à Darcy constant 0,010 à trois nouvelles lois,
sur 512, 1 024 et 2 048 cellules. Tester un tube lisse puis une hypothèse
de rugosité équivalente de 0,25 µm avec Haaland local sans chaleur.
Sur cette dernière hypothèse seulement, ajouter la convection vers une
paroi à 283,15 K, avec température de récupération de facteur 0,89 et loi
de Colburn évaluée dans le gaz. Tester uniquement la contribution turbulente
au-dessus de 10 000 en Reynolds. Suivre les limites du domaine de Prandtl.
La rugosité moyenne Ra ne détermine pas la rugosité de sable équivalente.

Exiger la conservation de masse, de quantité de mouvement et d’énergie
à 10⁻¹⁰ près de la valeur absolue de chaque flux intégré de frontière.
Rapporter les résultats des 55 couples avec les mêmes censures et origines
par niveau à PT201. Pour retenir une piste sur cette seule expérience,
exiger sur les deux grilles les plus fines les 42 passages observés, zéro
passage supplémentaire, une erreur moyenne absolue réduite à la fois sur
les 42 et sur les 55 délais plafonnés face au calcul à Darcy constant de
même grille. Vérifier en particulier PT212 à 20 bar et PT213 à 15 bar.
Une absence de franchissement n’établit pas à elle seule une bonne pression.
Il n’y a ni ajustement secondaire ni extension du domaine du moteur.
