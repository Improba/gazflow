# GasLib-135. Des volumes nominés aux retraits horaires

Le [fichier GasLib-135 de novembre 2021](https://gaslib.zib.de/download/testData/GasLib-135-v1-20211130.zip) porte l’unité `1000m_cube_per_hour` sur les 105 valeurs de débit du scénario. L’[article de présentation, section 2.1.5](https://www.mdpi.com/2306-5729/2/4/40) cite 40 et 660 avec une notation en volume normal par heure. Dans ce contrôle, le multiplicateur 1 000 provient de l’attribut XML du fichier identifié par son empreinte. Omettre ce facteur diviserait par mille la puissance mécanique liée au débit à hauteur et rendement fixes.

Le [lecteur](inputs135.py) vérifie séparément les six entrées à 660 000 et les 99 sorties à 40 000 m³ normaux par heure, ainsi que l’équilibre avant modulation. Avec la masse volumique de référence prise pour le banc, 0,785 kg/m³, les 3 960 000 m³ normaux par heure correspondent à 863,5 kg/s. Les cas B14 et le réglage 135-11 de B14-BIS appliquent 40 % des retraits, soit 345,4 kg/s avant modulation. L’indisponibilité porte sur une injection. Le retrait demandé suit le même profil qu’en nominal.

Depuis la racine du dépôt, sur le fichier d’origine de la campagne à contrôler, exécuter les commandes suivantes.

```sh
A=docs/science/validation/transient/b14
python3 -B "$A/inputs135.py" back/dat/GasLib-135.scn "$GAZFLOW_B14_FILE"
python3 -B -m unittest discover -s "$A" -p test_inputs135.py
```

Le contrôle repart des sorties XML en lisant les 25 valeurs horaires de chacun des 99 profils par variante, y compris les deux bornes de la journée. Il impose la grille, l’interpolation linéaire et le signe des soutirages. Le seuil de 10⁻¹² kg/s sur chaque consigne convertie couvre l’arrondi de la conversion de volume en masse et de la sinusoïde. Un transfert entre deux sorties est détecté même si la somme reste exacte. La masse demandée résulte de l’intégration trapézoïdale exacte du profil par morceaux.

| Variante B14 initiale | Maximum demandé (kg/s) | Masse demandée en 24 h (kg) |
|---|---:|---:|
| Nominal | 348,854 | 29 842 560,00 |
| Pointe | 355,762 | 30 031 457,29 |
| Indisponibilité | 348,854 | 29 842 560,00 |

Les 7 425 valeurs du fichier initial d’empreinte `f15912a3e934b39454fb33df8ed84be3dd886866efdc91c87a4572e4c20ca512` satisfont ce contrôle. Il ne valide ni les injections choisies, ni les [commandes des machines](commandes135.md), ni les livraisons obtenues. La révision du réseau et le fichier de journées doivent aussi être contrôlés avant le rejeu.

Données GasLib, CC BY 3.0. Voir la [notice du corpus](../../../../testing/corpus/README.md) et les mentions d’attribution du fichier source.
