# Premier passage d’une détente d’azote dans un tube

**Limite spatiale.** La [comparaison avec onze capteurs plus éloignés](trajet/README.md) montre quatre baisses annoncées avant la fin de la fenêtre et absentes des mesures.

À 5,13 MPa absolus et 10 °C, une loi de gaz réel rapproche le calcul des temps observés. **L’écart absolu moyen entre les délais calculés et mesurés passe de 95,7 µs en gaz parfait à 39,5 µs avec Peng-Robinson et à 19,6 µs avec HEOS.** Il s’agit du délai entre PT201 et PT205 sur cinq niveaux d’une seule détente. Les cinq observations sont corrélées. Le résultat ne mesure ni le temps de calcul ni les performances du moteur de réseau.

<!-- chiffres:azote -->
| Baisse depuis le repos (bar) | Délai mesuré (µs) | Écart gaz parfait (µs) | Écart Peng-Robinson (µs) | Écart HEOS (µs) |
|---:|---:|---:|---:|---:|
| 2 | 2105,2 | +64,7 | +22,0 | +5,2 |
| 5 | 2227,8 | +68,8 | +23,9 | +6,4 |
| 10 | 2477,3 | +88,3 | +37,7 | +18,8 |
| 15 | 2835,9 | +113,4 | +52,5 | +31,3 |
| 20 | 3402,8 | +143,3 | +61,6 | +36,4 |
<!-- fin:azote -->

L’écart signé est le délai calculé moins le délai observé entre les deux capteurs distants de 0,719 m. Pour la vitesse déduite des cinq capteurs par régression de la date sur la distance, les erreurs absolues moyennes valent respectivement 9,08, 3,39 et 1,24 m/s. Toutes les vitesses restent dans les plages de sensibilité aux mesures publiées avec le premier calcul GazFlow. Ces plages ne sont pas des intervalles de confiance. Elles ne permettent pas de départager les trois lois.

## Hypothèses et portée

Le [témoin idéal](README.md) et les [25 passages dérivés de l’essai 11 du SINTEF](confrontation.json) fixent les entrées. Les auteurs, la licence, les positions et les incertitudes sont détaillés dans le [protocole initial](protocole.md) et la [fiche des mesures](README.md). L’essai est exploratoire et a été défini après lecture des écarts en gaz parfait. Les cinq niveaux, les positions et les deux hypothèses de pression initiale restent inchangés. Le décalage de +1 bar porte les erreurs moyennes à 75,4, 18,2 et 6,5 µs. Cette variante teste la sensibilité à la convention de pression. La convention retenue reste 5,13 MPa absolus.

La [méthode de Munkejord et al., équation 3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=16) donne la vitesse de propagation d’un niveau de pression sur une isentrope. À la célérité locale c(p), on soustrait l’intégrale de 1/(ρ c) entre p et la pression initiale. La publication utilise Peng-Robinson pour l’azote. On ajoute la [loi de référence de Span et al. pour l’azote dans CoolProp](https://coolprop.org/fluid_properties/fluids/Nitrogen.html). Les implémentations et les traitements de capteurs peuvent différer de l’article. Aucun paramètre n’est ajusté aux temps observés.

Le calcul suppose une détente centrée, un tube droit, une ouverture instantanée, sans friction ni échange de chaleur. Tous les états intégrés restent au-dessus de la température critique de l’azote. À 5,13 MPa, la vitesse de propagation s’annule à environ 1,397 MPa pour HEOS contre 1,432 MPa en gaz parfait. À cette frontière, la vitesse du gaz atteint la célérité locale. **Le régime sonique reste en dehors du domaine du moteur de réseau.** Les retours d’onde, le débit de fuite au cours du temps, le mélange diphasique et la rupture mécanique restent hors de cette comparaison. Le refus applicatif de R21 reste en vigueur.

## Rejeu indépendant du noyau

Le [calcul](gaz_reel.py) lit les fichiers de ce répertoire sans les modifier.
Dans un environnement Python 3.12 isolé avec CoolProp 8.1.0, exécuter depuis
ce répertoire les commandes suivantes. Cette dépendance concerne cette
expérience uniquement. Elle ne modifie pas la version de l’oracle du lot L2.

```bash
set -eu
out=$(mktemp)
python3 -B gaz_reel.py > "$out"
cmp gaz_reel.json "$out"
python3 -B verifier_gaz_reel.py
```

Le [rapport](gaz_reel.json) contient les vitesses, les délais entre capteurs,
les écarts de quadrature et les deux pressions initiales.
Les [tests](verifier_gaz_reel.py) effectuent aussi une intégration en densité.
Le calcul compare 64 et 128 subdivisions de Simpson en pression. L’écart maximal est inférieur à 0,00000005 m/s sur les seuils et à 0,09 Pa sur la pression sonique. Les dix valeurs de vitesse en gaz parfait coïncident avec la solution analytique à 0,000001 m/s près. Un second chemin numérique inverse l’entropie en température à densité fixée et intègre c/ρ en densité par Gauss-Legendre. Il retrouve à 0,0001 m/s près les vitesses des vingt points en gaz réel et la condition sonique pour les quatre cas. Les deux chemins partagent les mêmes lois thermodynamiques.
