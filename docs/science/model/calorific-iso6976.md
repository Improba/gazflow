# Pouvoirs calorifiques et indice de Wobbe

Le module `gas::calorific` calcule le PCS et le PCI à partir de la composition molaire des 21 espèces GERG. L'appelant choisit séparément la température de combustion (0, 15, 20, 25 °C ou 60 °F) et celle de comptage (0, 15, 20 °C ou 60 °F). La pression absolue de comptage est 101 325 Pa. Le point 60 °F vaut 15 + 5/9 °C. Le calcul emploie les coefficients tabulés pour ce point. Pour les conditions contractuelles françaises citées par NaTran, sélectionner 0 °C pour les deux températures. [ISO 6976:2016](https://www.iso.org/standard/55842.html) · [Conditions générales NaTran, annexe 1](https://www.natrangroupe.com/sites/default/files/co/conditions-generales-au-01082025.pdf)

La somme pondérée des enthalpies molaires de combustion fournit le PCS. Le PCI retranche la chaleur de condensation de l'eau associée au bilan d'hydrogène, à la température de combustion choisie. Le gaz humide est décrit par sa fraction molaire d'eau mesurée. La masse molaire employée pour la conversion massique est celle de cette édition d'ISO 6976. Les coefficients du gaz de comptage, la masse molaire de l'air sec et sa compressibilité proviennent du même jeu de données. Le classeur de contrôle fournit les données dans les feuilles `Tables` et `Auxilary data`, puis calcule les propriétés dans `P_uP`. [Classeur officiel de l'annexe D](https://standards.iso.org/iso/6976/)

Les unités de sortie sont J/mol, J/kg et J/m³ aux conditions de comptage. Le module fournit les deux indices de Wobbe en J/m³, obtenus en divisant le pouvoir calorifique volumique correspondant par la racine carrée de la densité relative à l'air sec. La masse volumique est en kg/m³ et la densité relative est sans dimension. Pour un facteur de compression de référence inférieur ou égal à 0,9, `volume` vaut `None` et les résultats molaires et massiques restent disponibles. La méthode suppose un combustible normalement gazeux. Elle n'effectue ni calcul d'équilibre de phase ni propagation des incertitudes de composition. [Domaine d'application d'ISO 6976](https://www.iso.org/standard/55842.html)

## Contrôle indépendant

Les valeurs attendues proviennent de la ligne des résultats du classeur ISO, recalculée en lecture seule en sélectionnant les compositions et les températures ci-dessous. Le SHA-256 du classeur utilisé est `8a9434cda28731ce3713fe9032e0f249b9874e3373cdfc452bbdd8900881f9d6`. Les tolérances de 2 × 10⁻¹² en relatif couvrent l'arrondi du calcul binaire. Les incertitudes physiques du gaz réel relèvent d'une évaluation distincte.

| Exemple de l'annexe D | Combustion | Comptage | PCS (MJ/m³) | PCI (MJ/m³) | Wobbe supérieur (MJ/m³) |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1, gaz sec | 25 °C | 0 °C | 40,4966005721 | 36,5491361691 | 52,2118707534 |
| 2, gaz humide | 15 °C | 15 °C | 36,9481349861 | 33,2610889088 | 48,1950254756 |
| 3, gaz riche | 0 °C | 0 °C | 42,0013878627 | 37,8635629201 | 53,1657385114 |

L'exemple 3 contient 0,1015 % molaire de néopentane. Le test ajoute explicitement les propriétés de cette espèce au calcul calorifique de référence. L'interface de composition GERG conserve ses 21 constituants.
