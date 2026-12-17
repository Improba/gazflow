# C08 actif · critères fixés avant rejeu

Le témoin R10 comporte une entrée à 3 MPa absolus limitée à 8 kg/s,
une station sans dérivation commandée et une conduite horizontale de
2 500 m. La livraison exige au moins 3,3 MPa absolus. La source et la
livraison sont nominées au même débit utile. Seule la source peut
dépasser sa nomination à hauteur du combustible calculé au rejeu, dans
la limite absolue de 8 kg/s. L’essai strict sans cet apport doit refuser
les deux configurations à 6 kg/s. Aucune compression électrique.

Un seul piston par configuration, cylindrée 0,1 m³, vitesse de 1 à 8 s⁻¹,
taux de compression maximal 2, rendement adiabatique 0,8. Les deux
commandes imposent une pression de refoulement. Les consommations
thermiques constantes sont des données de test. Chaque moteur dispose
de 10 MW de puissance mécanique maximale déclarée. Le gaz parfait
isotherme à 300 K utilise R = 500 J/kg/K et cp = 1 750 J/kg/K.

| Machine | Refoulement (MPa abs.) | Puissance thermique (kW) | Combustible (kg/s) | Fixe (€/h) | Total (€/h) |
|---|---:|---:|---:|---:|---:|
| a | 3,5 | 1 000 | 0,02 | 12 | 62 |
| b | 3,6 | 2 000 | 0,04 | 15 | 115 |

Le PCI vaut 50 MJ/kg et le tarif du combustible 0,05 €/kWh. La
rugosité vaut 0,0001 m. En régime turbulent, avec S = πD²/4, le
[calcul indépendant](reference.py) applique les relations suivantes.

```text
λ = [−2 log10(0,0001 / (3,7 D))]⁻²
p_livraison² = p_refoulement² − λ L R T q² / (D S²)
q_source = q + puissance_thermique / PCI
```

D vaut initialement 0,20 m et passe à 0,22 m en année 5 pour le seul
renforcement. La borne du graphe néglige le combustible et la pression.
La grille commune des livraisons en kg/s vaut 6, 6,54, 6,55, 6,6, 7,
7,7, 7,96, 7,98 et 8. Chaque configuration disponible doit être essayée
sur chaque débit si la coupe est positive, et chaque décision doit
coïncider avec la référence. Un échec numérique ne vaut pas rejet
physique. Le meilleur service de cette grille donne une borne inférieure.

| Cas | Borne du graphe (kg/s) | Meilleur débit sur grille à 0,20 m | À 0,22 m |
|---|---:|---:|---:|
| Nominal | 8 | 7,96 | 7,98 |
| Perte de a | 8 | 7,96 | 7,96 |
| Perte de b | 8 | 6,54 | 7,98 |
| Perte de station | 0 | 0 | 0 |
| Perte de conduite | 0 | 0 | 0 |
| Perte de l’entrée | 0 | 0 | 0 |

À 0,20 m, a seule atteint la pression minimale à 6,5474686243 kg/s.
Les pressions à 6,54 et 6,55 kg/s valent 3 300 469,80050 Pa et
3 299 840,63146 Pa. À 0,22 m, les deux machines fourniraient une
pression suffisante à 8 kg/s, mais il manquerait 0,02 ou 0,04 kg/s
pour couvrir le combustible.

La demande vaut 6 kg/s en année 0 et 7 kg/s en année 5, plus 10 % de
réserve pour le contrôle de service. L’intervalle de débit non servi
est celui de C08. Pour la perte de b en année 5, exiger [0, 0,46]
avant renforcement et [0, 0] après. Les trois coupes communes imposent
[7, 7] au pire N-1 des deux variantes. Comparer les coûts en nominal
pour 100 h de demande exacte sans réserve à chaque horizon. Investir
4 000 € en année 5 seulement pour le renforcement. À 10 % d’actualisation,
exiger 13 340,59521518 € et 12 533,39749520 € respectivement.

Conserver les tolérances C07/C08 de 10⁻⁸ kg/s, 0,01 Pa et 10⁻⁶ relatif
au rejeu. Contrôler chaque point accepté face à la référence à 0,01 Pa,
10⁻⁸ kg/s et 10⁻⁶ €/h. Exiger une erreur de coût actualisé inférieure
à 0,01 €. Exiger une compression sans recyclage et l’absence de violation
des marges de vérification. Publier les commandes et motifs de refus.
