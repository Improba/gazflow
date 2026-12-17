# C12 · Transport actif sur GasLib-582

Le [protocole](protocol.json) a été gelé avant l’essai. Son empreinte SHA-256 est `184e4b4b8d2a22c09217c03c8e3d37059722add9d69deb60a1eccd3e0c12898f`. Le banc distingue le service publié, les hypothèses ajoutées et le verdict du rejeu. Le critère de comparaison porte sur deux états stationnaires de même service livré et de stock total comparable.

## Trois questions distinctes

1. **Référence C07.** Retrouver le [point vérifié sur la nomination cold_3104](../c07/README.md#point-vérifié-sur-gaslib-582) à 100 %, aux commandes d’étude inchangées. Les décisions publiées `dG_1=d1` et `dG_2=d1_3` sont sélectionnées. Les cinq stations sont arrêtées. Le contrôle attend 381,40867278 kg/s livrés et 7 871 006,23 Pa absolus à `sink_122`. Les échecs C07 sur `mild_618`, `cold_13` et `warm_95_2051` restent documentés séparément.
2. **Demande publique avec compression.** Conserver les débits de la nomination. Régler à 48 bar absolus la sortie du régulateur 21 et demander 64 kg/s à l’aspiration de la station 5. Les régimes actifs admettent que la source 28 compense le combustible en plus de sa nomination. Ces commandes et cette convention de combustible sont des hypothèses d’étude. Même en cas de succès, la nomination avec débit d’ancrage strictement fixé reste une autre question.
3. **Transfert ajouté.** Fermer le régulateur 21. Les débits nuls de `source_26` et `sink_128` deviennent respectivement +64 et −64 kg/s, pour une livraison totale attendue de 445,40867278 kg/s. Aucun autre soutirage ne change. Le transfert impose le passage par la station 5. Les deux variantes A et B utilisent le turbocompresseur `compressor_1`, configuration `config_2` et ambiance de 288,15 K. A fixe l’aspiration à 48 bar absolus et B à 49 bar absolus. Ces deux cas sont synthétiques sur le réseau public.

La machine à piston `config_1` déclare un couple maximal nul dans le catalogue. Le banc n’invente pas de capacité et n’utilise pas cette machine pour la comparaison. Le choix de configuration et les consignes restent imposés. Aucun coût ni optimum n’est inféré des puissances.

## Rejeu et comparaison

Le programme vérifie les empreintes des fichiers, importe les 582 nœuds et 609 arcs et reprend les commandes et les niveaux initiaux des zones à débit nul de C07. La résolution du candidat porte sur les 568 nœuds et 586 arcs en service avec les 278 conduites. Le vérificateur NoVa réétablit les composantes depuis le réseau entier et refait le calcul avec GERG-2008 direct, Gaz H, 288,15 K et Colebrook-White. Les six îlots à débit nul hors service reprennent l’équilibre analytique à 5 MPa de C07. Ils ne contiennent aucune conduite avec stock. Le calcul des masses nominées utilise la masse volumique normale publiée de 0,82 kg/m³.

Le [contrôle Python](audit.py) repart des XML en réutilisant les lecteurs indépendants de C07. Il examine les 160 frontières, les sens du CDF, les pressions nominées, les limites des nœuds et conduites, les ports même fermés, le bilan de chaque nœud, les débits de station et l’appoint de combustible. Le débit de sortie vaut le débit d’entrée diminué du combustible prélevé à l’aspiration. Une station active doit faire monter la pression avec hauteur, débits et puissance positifs, sans violation d’enveloppe. Les seuils de NoVa restent 1 Pa, 10⁻⁶ kg/s et 10⁻⁶ en relatif. Le contrôle ne recalcule ni la loi de quantité de mouvement ni les propriétés thermodynamiques.

Pour une conduite, le stock est l’aire de section multipliée par la longueur et la masse volumique de la cellule calculée par le moteur. La discrétisation stationnaire utilise une cellule par conduite. La somme des 278 stocks est recalculée à partir des dimensions du XML. L’écart absolu entre A et B doit rester inférieur ou égal à 1 kg. Pour égaliser les stocks, B ajuste la pression de la source 28 par la méthode de la sécante entre 83,6 et 84,2 bar absolus, en commençant à 83,9 puis 83,8 bar. Le budget est de six essais au plus. Une violation ou un échec n’est pas assimilé à une preuve d’impossibilité.

L’égalité du stock total stationnaire ne garantit pas une distribution spatiale identique. Ce banc ne mesure ni les stocks de début et fin d’une journée, ni le coût énergétique de la transition, ni l’effet amont d’une pression d’alimentation différente. Une économie sur un plan journalier exigerait un rejeu transitoire depuis un état commun, avec les mêmes engagements et un bilan terminal contrôlé. La [journée synthétique de faible débit](../../../../../back/crates/gazflow-io/tests/transient_day_582.rs) utilise des commandes et une demande distinctes.

## Reproduction et provenance

Les fichiers GasLib v2 du 29 novembre 2021 proviennent de l’équipe [GasLib](https://gaslib.zib.de/data.html). Voir [GasLib, a Library of Gas Network Instances](https://doi.org/10.3390/data2040040), Pfetsch et al., [Validation of Nominations in Gas Network Optimization](https://opus4.kobv.de/opus4-zib/files/1653/ZR-12-41_revised.pdf) et la licence [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). Le protocole identifie les quatre fichiers et les commandes C07 par empreinte. Les XML ne sont pas redistribués ici.

Avec les données dans `back/dat`, monter un répertoire de résultats inscriptible sur `/evidence` et lancer dans le conteneur depuis `back`

```sh
cargo run --locked --release -p gazflow-io --example c12_active_582 > /evidence/c12-582.jsonl
```

Depuis la racine du dépôt, en remplaçant le chemin du journal par son emplacement sur l’hôte

```sh
lot=docs/science/validation/nominations/c12-582
python3 -B -m unittest discover -s "$lot" -p test_audit.py
python3 -B "$lot/audit.py" /evidence/c12-582.jsonl back/dat
```

La sortie brute conserve aussi les rejets. Le code de sortie de l’audit est nul uniquement si la référence et une paire comparable ont été retrouvées. La demande publique avec compression a son propre verdict. Le temps global inclut l’import, les calculs, les vérifications Rust et la production du journal. Le pic mémoire `VmHWM` de ce processus Linux est rapporté en Kio. La compilation et le contrôle indépendant Python sont exclus.

## Résultats du 17 décembre 2026

Les [six points calculés](results.json) ont passé le rejeu NoVa et le contrôle XML indépendant. À demandes publiques, le turbocompresseur aspire 64 kg/s, comprime de 47,945 à 81,034 bar absolus et restitue 63,581330 kg/s. La source 28 fournit 239,129781 kg/s au lieu de 238,711111 kg/s pour compenser exactement le combustible. Le stock stationnaire est inférieur de 91 904,177 kg à celui du point C07 arrêté. Cette différence interdit de comparer ces deux puissances comme celles de plans équivalents.

| Point | Livraison, kg/s | Ancre, Pa absolus | Stock, kg | Arbre, MW | Combustible, kg/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| C07 arrêté | 381,408673 | 8 390 000 | 34 499 833,740 | 0 | 0 |
| Demande publique et appoint | 381,408673 | 8 390 000 | 34 407 929,563 | 5,481592 | 0,418670 |
| A | 445,408673 | 8 390 000 | 34 397 001,124 | 5,431601 | 0,415717 |
| B, premier essai | 445,408673 | 8 390 000 | 34 405 364,840 | 5,198758 | 0,401963 |
| B, deuxième essai | 445,408673 | 8 380 000 | 34 387 424,314 | 5,185300 | 0,401168 |
| B, troisième essai | 445,408673 | 8 385 338,088 | 34 397 000,632 | 5,192486 | 0,401593 |

Les deux premières pressions d’ancrage de B donnent des écarts de stock de +8 363,716 et −9 576,810 kg. Le troisième essai de B satisfait le critère à −0,492 kg. Sa puissance d’arbre est inférieure de 239,115 kW à celle de A, avec des pressions d’entrée différentes. L’énergie nécessaire en amont pour assurer ces pressions reste inconnue.

Chaque point comporte 5 474 marges NoVa. La plus petite marge aux bornes de pression nominées des six points est de +31 325 Pa à la source 28. Le plus grand déséquilibre nodal recalculé est de 5,69 × 10⁻¹⁴ kg/s. Les trois circulations indéterminées des raccords courts 61, 71 et 73 sont fixées à zéro et signalées. La garde indépendante refuse sur copies de A les six altérations de pression, combustible, vitesse de machine, débit, livraison et stock. Cinq tests unitaires contrôlent aussi les témoins négatifs et la progression des essais B.

Un premier lancement du banc a retrouvé C07 avant d’échouer lors de la préparation de la commande active. Le choix discret avait déjà remplacé le modèle de commande par l’arrêt. La commande de la station 5 est désormais construite explicitement avec les paramètres gelés. L’exécution complète en profil optimisé a pris 0,925 s, pour un maximum résident de 12 896 Kio dans le processus. Cette mesure unique sur quatre processeurs autorisés ne fixe pas de garantie de délai.
