# B13. Comparaison temporelle de TR-BDF2

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Le [rejeu du 27 décembre](#reprise-des-bascules-le-27-décembre-2026) couvre les deux
lois de stockage sur C4. Il conserve les essais antérieurs et leurs refus ci-dessous.

La [campagne sur quatre rampes](pointes/campagne/README.md) applique les contrôles horaires ci-dessous à un plafond de 1 800 s et reprend le cas calme à 300 s. Le [contrôle des minima](pointes/minima.md) mesure séparément l’écart dû à l’échantillonnage.

[Extension sur trois pointes de demande](pointes/README.md). Elle distingue la précision aux heures communes,
les extrema entre les relevés et le refus au changement de pente à midi. Le protocole initial reste inchangé.
Le [raffinement à 10 %](pointes/raffinement.md) isole la sensibilité aux pas,
au choix des dates de comparaison et au maillage.

## Protocole fixé avant les calculs

Chaque cas a quatre trajectoires indépendantes sur le même maillage. Le
doublement adaptatif reste le défaut. La seconde trajectoire change uniquement
l’estimateur pour la paire embarquée brute. Les deux autres imposent le pas
sans estimation, à deux niveaux de raffinement. Aucune interpolation. Les
instants de restitution sont des nœuds du calendrier, fin comprise. L’état
initial est commun et exclu des maxima.

| Cas | Instants en s | Pas adaptatif maximal, s | Pas imposés, s | Pression absolue, Pa | Débit, kg/s | Stock, kg | Bilan cumulé, kg |
|---|---|---:|---|---:|---:|---:|---:|
| Tube | 10, 20, …, 120 | 5 | 0,125 puis 0,0625 | 50 | 0,05 | 0,1 | 0,000001 |
| D14, GasLib-135 | 3 600, 7 200, …, 86 400 | 300 | 150 puis 75 | 100 | 0,01 | 10 | 0,001 |

Ces enveloppes expérimentales sont proposées pour la comparaison numérique.
Elles ne constituent pas une précision garantie du modèle. Sur le tube, 50 Pa
représentent 0,5 mbar et 0,05 kg/s un quarantième du débit initial. Sur
D14, les seuils retiennent une résolution de 1 mbar et de 10 g/s. Les seuils
de stock sont distincts du défaut de conservation. Ils comparent deux
inventaires à temps égal, alors que le bilan vérifie chaque étude isolément.

1. Exiger les deux références complètes et sans réduction de pas. Pour chaque
   grandeur, le maximum de l’écart absolu entre elles doit rester dans **un
   quart** de son seuil. Sinon, le raffinement est insuffisant.
2. Examiner séparément le doublement et l’embarqué face à la plus fine. Exiger
   les trois seuils sur tous les points et toutes les dates. Publier aussi
   l’écart direct entre les estimateurs, qui ne valide aucun des deux à lui seul.
3. Vérifier le bilan cumulé en valeur absolue, au maximum de tous les pas du
   tube et à l’instant final pour D14. Signaler toute interruption. Aucun
   préfixe ne compte comme une journée ou un essai terminé.
4. Le maximum de l’estimation normalisée sur les pas acceptés du tube décrit
   le contrôle local. Une valeur inférieure à un ne borne ni l’écart de
   trajectoire, ni l’erreur spatiale. Le dump D14 existant ne donne pas cette
   estimation.

Le tube horizontal de 500 m et diamètre 0,8 m comporte 50 mailles. Gaz idéal,
300 K, constante spécifique 500 J/(kg K), frottement constant 0,02. La pression
amont vaut 3 MPa. Le soutirage aval passe linéairement de 2 à 4 kg/s entre 0
et 30 s, puis à −2 kg/s à 90 s et reste à cette valeur jusqu’à 120 s. Vérifier
l’inversion aussi à l’amont, où le débit est libre. Comparer les 51 points
de conduite, extrémités comprises. Conserver les tolérances adaptatives de
StepControl, dont le plancher absolu de débit de 0,000001 kg/s. Minimum
temporel demandé de 0,05 s, soumis au plancher physique de chaque essai.

D14 conserve la journée calme, la nomination publiée, les 29 stations en
dérivation forcée, les 3 533 mailles et les sorties détaillées à chaque pas.
Comparer les 135 pressions nodales et les 170 débits d’éléments disponibles
dans le dump. Le pas minimum demandé reste 60 s. Une restitution horaire ne
détecte pas les extrema entre deux heures.

Ces deux cas ne qualifient ni les bascules de C1, C4 et C5, ni les manœuvres
actives B14, ni le redémarrage après discontinuité, ni les réseaux 582 et
4 197. Le maintien du défaut s’impose quel que soit le résultat de ce banc.

## Reproduction dans le conteneur

Employer la [procédure CPU et corpus du banc D14](../../benchmarks/d14-full-networks/README.md).
Relever les ressources de l’hôte dans `/results/host.json` avant son
plafonnement. Vérifier la visibilité des quotas parents et l’absence d’autre
consommation du budget partagé. Depuis `back` dans le conteneur Linux borné,
avec `/results` inscriptible et le corpus D14 disponible en lecture seule,
exécuter chaque commande séparément. N’exécuter aucun test en parallèle. Le
banc compact nécessite seulement les dépendances de gazflow-core.

```sh
E=../docs/science/validation/transient/b13
export RAYON_NUM_THREADS=1 OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest discover -s "$E"
cargo build --locked --release -j 1 -p gazflow-core --example b13_estimators
target/release/examples/b13_estimators > /results/tube.json
python3 -B "$E/audit.py" tube /results/tube.json
```

Le tube force Rayon à un fil et conserve le préfixe temporel et le diagnostic
si le solveur interrompt un calcul. Le JSON brut du producteur n’est pas un
verdict. Une erreur sur le tube ne dispense pas de mesurer D14 séparément.
Construire le banc D14 ou réutiliser son exécutable identifié au préalable.
Définir `D14_BINARY` avec le chemin exact annoncé par Cargo.

```sh
cargo bench --locked -j 1 -p gazflow-io --features nlp-ipopt,d14-timings --bench d14_full_networks --no-run
python3 -B "$E/run_d14.py" "$D14_BINARY" /results/estimate --host /results/host.json
python3 -B "$E/audit.py" d14 /results/estimate
```

Le lanceur D14 crée un nouveau répertoire et force un fil. Avant et après
chaque exécution il vérifie les ressources et le binaire. Les quatre sorties
brutes, leurs dumps et leurs métadonnées permettent de rejouer l’audit. Un
dépassement du budget de 2 s reste un calcul complet. Une interruption
arrête le lanceur et laisse le diagnostic de l’essai sur disque.

Le réducteur renvoie 0 si les deux trajectoires adaptatives satisfont les
contrôles et 1 en cas d’écart ou d’interruption. Des données incohérentes
déclenchent une exception sans verdict. Les mesures de durée sont des
observations d’un passage par bras, dans l’ordre indiqué. Elles incluent
l’observateur léger du tube mais excluent l’écriture des dumps. Le temps
de processus D14 inclut en plus l’initialisation, les contrôles et les
sorties. Pour tout classement de performances, reprendre les mesures
alternées du protocole B13. Conserver les dumps hors dépôt et respecter les
conditions du corpus.

## Sentinelles complémentaires

Ces contrôles distincts rejouent les lois et seuils existants. Ils ne
comparent pas deux trajectoires adaptatives entre des dates de restitution.

```sh
cargo test --release --locked -j 1 --no-fail-fast -p gazflow-core \
  --test transient_station --test transient_mode_hysteresis --test transient_restart \
  -- b13_estimators --ignored --nocapture --test-threads=1
cargo run --release --locked -j 1 -p gazflow-core --example b14_active_maneuvers \
  -- b13-estimators > /results/active.jsonl
python3 -B "$E/switches.py" /results/active.jsonl
```

- C4, sur la station électrique, exige les équations actives successives, la
  pression, le débit et la puissance aux paliers de 7 200 et 14 400 s. C5, sur
  le régulateur, vérifie les deux bascules et la reprise Euler après les
  changements de pente. Le plafond de quatre rejets est celui de chaque
  témoin adaptatif, à 250 m pour C4 et à 500 m pour C5.
- Le test de redémarrage reprend les fermetures à 60 et 120 cellules. Il
  conserve son réglage volontairement permissif de tolérance relative 10
  pour isoler le redémarrage, l’amplitude du saut, le dépassement du front,
  sa variation totale et le retour à TR-BDF2. Il ne valide pas les tolérances
  temporelles usuelles.
- L’option `b13-estimators` de l’exemple B14 active l’adaptation sur le
  [train de compression](../b14/manoeuvres.md) à 125 m et plafond 4 s. Les
  oracles de puissance, combustible, bilan et action retardée restent ceux de
  B14. Le crochet de franchissement et sa tolérance sont publiés séparément
  de la couverture. Le même exemple reprend le calendrier C5 de C1 avec
  deux maillages du [domaine étudié](../b14/regularite.md), à 500 et 200 m.
  Une interruption à 500 m a déjà été observée sur cette famille. La sortie
  1 de `switches.py` indique une couverture incomplète, même si les deux
  estimateurs s’arrêtent pour la même raison. Aucune valeur manquante n’est
  extrapolée. Un calcul achevé doit aussi satisfaire les valeurs C1 aux
  deux paliers.

## Premier résultat du tube à 50 cellules

Le calcul adaptatif par doublement s’arrête à **68,488638336 s** après
346 pas acceptés. À cet instant, le débit demandé approche de zéro, prévu
à 70 s. L’embarqué s’arrête à **0,124934760 s**, après son unique pas
accepté. Pour chacun, le plus petit pas admissible lors du rejet vaut
0,088154703 s. L’erreur locale normalisée au rejet atteint respectivement
1,245840 et 2,716820. Le pas demandé ne peut plus diminuer suffisamment
pour satisfaire à la fois la tolérance d’erreur et le plancher inverse de
Courant des étages. Aucun des deux essais ne couvre l’inversion imposée à 70 s.

Les références imposées atteignent 120 s et l’inversion à l’amont, avec
960 puis 1 920 pas, sans rejet. Les maxima du défaut cumulé sont de
4,42 × 10⁻¹⁰ et 7,45 × 10⁻¹⁰ kg. La comparaison entre ces deux références
ne respecte cependant pas tous les seuils fixés.

| Écart absolu des références | Maximum | Date | Limite de raffinement | Verdict |
|---|---:|---:|---:|---|
| Pression au point 13 | 26,500 Pa | 110 s | 12,5 Pa | Dépassement |
| Débit à l’entrée | 0,050726 kg/s | 120 s | 0,0125 kg/s | Dépassement |
| Stock | 0,011803 kg | 110 s | 0,025 kg | Respectée |

Cette référence est insuffisante. Il ne faut comparer ni la précision ni
le temps à horizon complet des deux estimateurs à partir de ces préfixes.
Le témoin est conservé comme échec.

- SHA-256 du résultat `c4cae5fd757c1540a96dbde953f985d5e6ab8222079b5a3a7a83bb49ceb00995`
- SHA-256 du [rapport à 50 cellules](tube-audit.json) `8d1c37c8120fd948c19f67ae0c37ffa5ebcd5eb8e38d306c19605b6d861aa289`

## Deuxième protocole du tube, à 200 cellules

Pour ce gaz parfait non convectif, le plancher d’un étage est
`Δx / (2 √150000)`. Une maille de 2,5 m au lieu de 10 m abaisse ce
plancher de 0,012909944 à 0,003227486 s. Le pas adaptatif minimal associé
au doublement, commun aux deux contrôleurs dans cette étude, passe ainsi
d’environ 0,088155 s à 0,022039 s. Le minimum demandé est divisé par
quatre, à 0,0125 s, pour éviter de remplacer la contrainte physique par
la borne de configuration. Les deux pas de référence sont aussi divisés
par quatre, à 0,03125 et 0,015625 s. Le second reste au-dessus du
plancher TR-BDF2 sans doublement, proche de 0,01102 s.

Ce second essai repose sur le même tube, la même perturbation et le même
plafond adaptatif de 5 s. La grille de restitution, les tolérances, le
contrôle de bilan et tous les critères du tableau initial restent inchangés.
Le contrôle spatial porte maintenant sur les 201 points. Le changement de
maillage peut aussi modifier la raideur et la dissipation numérique.
Un éventuel succès ne démontrerait pas la convergence spatiale et ne
remplacerait pas le premier essai.

```sh
cargo run --locked --release -j 1 -p gazflow-core --example b13_estimators_refined > /results/tube-refined.json
python3 -B "$E/audit.py" tube-refined /results/tube-refined.json > /results/tube-refined-audit.json
```

## Résultat à 200 cellules et décision

**Le raffinement permet au doublement de terminer l’essai. L’embarqué
s’arrête à 30 s.** Le pas imposé de 0,03125 s couvre 120 s en 3 840 pas,
celui de 0,015625 s en 7 680 pas. Tous deux terminent sans rejet. Les
défauts maximaux de bilan cumulé sont respectivement de 9,44 × 10⁻¹⁰ kg
et de 2,41 × 10⁻⁹ kg. Le contrôle de raffinement satisfait désormais les
trois limites fixées avant l’essai.

| Grandeur | Écart maximal entre références | Limite de raffinement | Écart maximal du doublement à la plus fine | Seuil de trajectoire |
|---|---:|---:|---:|---:|
| Pression aval | 9,237 Pa à 100 s | 12,5 Pa | 22,004 Pa à 90 s | 50 Pa |
| Débit amont | 0,007431 kg/s à 60 s | 0,0125 kg/s | 0,037214 kg/s à 120 s | 0,05 kg/s |
| Stock | 0,000883 kg à 110 s | 0,025 kg | 0,009763 kg à 110 s | 0,1 kg |

Le doublement atteint les 120 s avec 718 pas acceptés, 130 rejets et
5 088 étages implicites. Le débit libre à l’entrée passe de +0,868867 kg/s
à 60 s à −0,150918 kg/s à 70 s. Ce changement de signe établit
l’inversion sans dater plus précisément le passage par zéro. Le défaut
maximal de bilan cumulé vaut 2,89 × 10⁻⁹ kg, sous la limite de 10⁻⁶ kg.
Le maximum de l’estimateur local sur les pas acceptés vaut 0,999467.
Les trois écarts de trajectoire du tableau sont mesurés séparément sur
les douze dates communes.

L’embarqué accepte 176 pas jusqu’au sommet du soutirage, à 30 s. Lors
de la tentative de reprise après ce changement de pente, l’erreur
normalisée atteint 1,919754 pour le plus petit pas admissible,
0,022038676 s. Le plancher de chaque étage vaut encore 0,003227486 s.
Cet arrêt intervient avant l’inversion et exclut une comparaison des
trajectoires et des durées sur l’horizon complet. Dans les deux rapports,
`balance_ok: false` sur une trajectoire interrompue indique que le bilan
sur 120 s ne peut pas être validé. Ce drapeau seul ne signale pas un
dépassement numérique sur le préfixe.

**L’essai comparatif reste négatif.** Le doublement satisfait les seuils
sur ce maillage et ce profil. Le passage à 200 cellules n’a pas suffi à
qualifier l’estimateur embarqué. Aucun changement de défaut ni gain de
temps général ne se déduit de ces essais.

- SHA-256 du résultat `19892eeb4dc24094a5e344aad302b33c714730372d0c17e7a377b2b2261f6d07`
- SHA-256 du [rapport à 200 cellules](tube-refined-audit.json) `9bfca3970a9b59632aff78699ce984999c511be5f7b26ec94c5e0b940852f46b`

Seules les synthèses JSON des deux audits sont conservées ici. Elles
ont été reproduites à l’octet près depuis les sorties brutes d’origine.
Les empreintes identifient ces passages précis. Les durées de calcul
figurent dans les fichiers et peuvent changer au rejeu.

## Reprise des bascules le 27 décembre 2026

Le [contrôleur](../../../model/07-numerics.md#calendrier-et-contrôle-du-pas)
utilise la date de fin de l'essai rejeté pour proposer les pas Euler
suivants. À chaque pas il résout les équations, contrôle à nouveau le
régime et estime l'erreur si le régime est inchangé. Le premier rejet reste
compté, de même que tout nouvel essai refusé. Sur C4, une résolution
TR-BDF2 à deux étages disparaît par prédiction répétée évitée. Le contrôle
du pas Euler correspondant coûte une factorisation supplémentaire. Les
deux pas qui franchissent effectivement la limite restent sans estimation.

Comparaison avec le contrôleur de `5c3f9fee` sur les mêmes entrées C4.
Le plafond reste de quatre rejets, avec zéro réduction de pas imposée.
L'erreur maximale est le maximum normalisé des seules estimations publiées.
Le bilan est le maximum absolu du défaut cumulé sur tous les pas acceptés.

| Stockage | Estimateur | Rejets avant / après | Étages avant / après | Pas acceptés | Pas estimés avant / après | Erreur maximale | Bilan (kg) |
|---|---|---:|---:|---:|---:|---:|---:|
| Isotherme | Doublement | 4 / 4 | 673 / 673 | 197 | 195 / 195 | 0,835080 | 1,834 × 10⁻⁶ |
| Isotherme | Embarqué | 6 / 4 | 355 / 351 | 208 | 204 / 206 | 0,830303 | 1,227 × 10⁻⁶ |
| Relaxation | Doublement | 8 / 3 | 687 / 677 | 192 | 185 / 190 | 0,733949 | 1,508 × 10⁻⁶ |
| Relaxation | Embarqué | 4 / 4 | 348 / 348 | 201 | 199 / 199 | 0,675421 | 7,927 × 10⁻⁷ |

Le [test de station](../../../../../back/crates/gazflow-core/tests/transient_station.rs)
vérifie les deux paliers et la succession des équations actives. Il contrôle
à chaque pas le stock par demi-volumes, l'égalité des débits de la station
électrique, le combustible nul et les puissances mécanique et électrique à
1 W près avec le rapport des pressions et le rendement adiabatique. Sur les
pas Euler, il vérifie aussi la masse échangée d'après les deux débits de
frontière. Le test ordinaire en relaxation exige désormais lui aussi au
plus quatre rejets. Le régulateur C5 à 500 m termine en 154 pas par
estimateur avec deux rejets et 558 étages par doublement, trois rejets et
264 étages par estimation embarquée.

Les intervalles des deux changements d'équation et les nombres de pas
acceptés n'ont pas changé sur C4. Le test relève séparément le dernier
état sous l'ancienne équation et le premier sous la nouvelle, à l'aller
puis au retour. Chaque constat abandonne l'échéance mémorisée. Les
intervalles peuvent encore atteindre 150 s. Le budget de rejets ne
qualifie pas la datation.

| Stockage | Estimateur | Passage à la pression limite (s) | Retour à la consigne (s) |
|---|---|---:|---:|
| Isotherme | Doublement | 2 155,004 à 2 305,004 | 8 496,280 à 8 646,280 |
| Isotherme | Embarqué | 2 262,456 à 2 299,956 | 8 541,840 à 8 691,840 |
| Relaxation | Doublement | 2 222,417 à 2 297,417 | 8 629,307 à 8 638,682 |
| Relaxation | Embarqué | 2 203,519 à 2 353,519 | 8 538,121 à 8 688,121 |

### Trajectoires près des bascules

Le diagnostic reprend les deux fenêtres [B03](../b03-c4-station-restart.md),
de 2 180 à 2 350 s et de 8 500 à 8 790 s. Il compare les maxima des écarts
absolus de pression de refoulement, de débit d'aspiration, de stock de la
conduite et de puissance d'arbre. Les dates de constat proviennent de la
première solution acceptée sous la nouvelle équation. Le retard est la
différence de ces dates entre deux calculs, sans interpolation du régime.

Trois références par stockage couvrent les deux fenêtres jusqu'à 8 800 s.
Le pas indiqué est le plafond imposé. Les reprises de mode peuvent le
raccourcir, même en l'absence de réduction pour échec de Newton.
La comparaison spatiale passe de 125 à 62,5 m au plafond de 1 s. La
comparaison temporelle passe de 1 à 0,5 s à 62,5 m. Le contrôle fait
varier un réglage à la fois. Les planchers inverses de Courant dépendent
du maillage et les dates acceptées peuvent donc changer avec l'espace.
Chaque ligne utilise les dates du calcul le moins fin et interpole
linéairement les grandeurs continues du plus fin à ces dates.

| Stockage | Raffinement | Pression (Pa) | Débit (kg/s) | Stock (kg) | Arbre (W) |
|---|---|---:|---:|---:|---:|
| Isotherme | Espace | 0,1154 | 0,000121 | 0,00403 | 9,73 |
| Isotherme | Temps | 0,0174 | 0,000280 | 0,00218 | 22,60 |
| Isotherme | Les deux | 0,1270 | 0,000283 | 0,00396 | 22,83 |
| Relaxation | Espace | 0,1137 | 0,000013 | 0,00401 | 1,08 |
| Relaxation | Temps | 0,1888 | 0,000242 | 0,00204 | 19,50 |
| Relaxation | Les deux | 0,1557 | 0,000244 | 0,00413 | 19,70 |

En isotherme, les deux calculs plafonnés à 1 s constatent les bascules à
2 295,5 et 8 631 s. La référence à 0,5 s les constate à 2 295,388 et 8 631 s.
En relaxation, les deux calculs à 1 s donnent 2 295,5 et 8 631,5 s,
puis celui à 0,5 s donne 2 295,375 et 8 631,25 s.

Les quatre études adaptatives à 250 m vont jusqu'à 14 400 s. Pour chaque
grandeur, le premier nombre ci-dessous utilise les dates adaptatives avec
interpolation de la référence à 62,5 m et 0,5 s. Le second utilise les
dates de cette référence avec interpolation des sorties adaptatives.
Cette seconde mesure inclut l'effet de la restitution entre deux solutions
parfois espacées de 150 s. Elle expose une perte de résolution qui peut
passer inaperçue aux seules dates adaptatives.

| Stockage | Estimateur | Retards aller / retour (s) | Pression (Pa) | Débit (kg/s) | Stock (kg) | Arbre (kW) |
|---|---|---:|---:|---:|---:|---:|
| Isotherme | Doublement | 9,62 / 15,28 | 665 / 916 | 0,1892 / 0,1855 | 5,430 / 5,692 | 15,251 / 14,951 |
| Isotherme | Embarqué | 4,57 / 60,84 | 1 581 / 2 491 | 0,0975 / 0,2389 | 13,401 / 16,756 | 7,860 / 23,785 |
| Relaxation | Doublement | 2,04 / 7,43 | 43 / 184 | 0,0506 / 0,0498 | 0,939 / 1,405 | 4,079 / 4,018 |
| Relaxation | Embarqué | 58,14 / 56,87 | 1 514 / 3 247 | 0,000082 / 0,3210 | 13,044 / 20,074 | 2,835 / 31,954 |

En relaxation avec l'embarqué, le premier passage à la limite est
constaté à 2 353,519 s, après la fin de la première fenêtre. Le seul
point adaptatif dans cette fenêtre est à 2 203,519 s. L'écart de débit
de 0,000082 kg/s aux dates adaptatives masque ainsi une partie de la
transition. La largeur de 150 s du pas reste une limite de résolution.

La preuve repose sur un cas construit, des équilibres calculés
analytiquement et un raffinement avec le même solveur. Les écarts près
des changements de régime persistent sur les deux stockages. Le respect
du budget de rejets et du seuil local sur les pas estimés ne suffit pas
pour qualifier les marges instantanées ni le retard physique sur un
réseau instrumenté.

Reproduction depuis `back` dans le conteneur de validation borné.

```sh
cargo test --locked --offline --profile validation -p gazflow-core \
  --test transient_station --test transient_mode_hysteresis \
  -- b13_estimators --ignored --nocapture --test-threads=1
cargo test --locked --offline --profile validation -p gazflow-core \
  --test transient_station -- c4_measures_the_trajectory --ignored --nocapture --test-threads=1
```

## Contrôle des bascules le 26 décembre 2026

Le [témoin de fermeture](../../../model/ruptures57.md) reproduit le refus
de l'embarqué brut et contrôle la nouvelle vérification par doublement
après un redémarrage. Les deux maillages adaptatifs passent les critères
de forme et de coût en pas acceptés. Le résultat du 17 décembre ci-dessous
reste celui du contrôleur antérieur.

Pour C4, le [test facultatif](../../../../../back/crates/gazflow-core/tests/transient_station.rs)
exécute les quatre combinaisons avant de statuer. Au même seuil historique
de quatre rejets et sans réduction imposée, les nombres de rejets sont les suivants.

| Stockage | Doublement | Embarqué |
|---|---:|---:|
| Isotherme | 4 | 6 |
| Relaxation thermique | 8 | 4 |

La sentinelle `b13_estimators_c4_station` était alors en échec pour deux
combinaisons. La conformité des contrôles de pression, débit et puissance
ne suffisait pas à tenir le budget de rejets. L'essai ordinaire du stockage
par défaut gardait alors son critère propre de huit rejets.

La [trace des tentatives](../c05/relaxation57/README.md#diagnostic-séparé-du-premier-pas-et-des-rejets-c4)
du moteur `9293b12c` sépare les rejets pour changement d'équation et
les rejets sur erreur locale. Les comptes portent sur la trajectoire C4
complète, sans fusionner les essais qui visent une même bascule.

| Stockage | Estimation | Changements d'équation détectés sur les essais | Erreur locale > 1 | Total |
|---|---|---:|---:|---:|
| Isotherme | Doublement | 2 | 2 | 4 |
| Isotherme | Embarquée | 4 | 2 | 6 |
| Relaxation | Doublement | 7 | 1 | 8 |
| Relaxation | Embarquée | 2 | 2 | 4 |

En relaxation avec doublement, le retour vers la consigne est annoncé
à partir de 8 348,057 s par une tentative de 300 s. Les reprises Euler
de 150, 75, 37,5 puis 18,75 s restent du côté initial. Après chacune,
TR-BDF2 retrouve un changement sur sa tentative suivante. La reprise
de 9,375 s franchit enfin le seuil. Cela produit cinq rejets pour cette
seule transition. En isotherme embarqué, la première bascule produit trois
rejets de ce type. Dans les deux cas, les rejets sur erreur ont été
prononcés par le doublement, également utilisé au réamorçage de l'embarqué.
Ces chiffres ne justifient pas de supprimer les essais intermédiaires.
Conserver une borne de franchissement exigerait de la revalider après
chaque évolution de l'état, avec contrôle du retard et du coût en étages.

## Résultat des bascules au 17 décembre 2026

Sur une exécution séquentielle en profil release, le régulateur C5 prend
151 pas, quatre rejets et 538 étages avec doublement. En mode embarqué,
il prend 170 pas, cinq rejets et 298 étages. Sur la station C4, le nombre
de rejets passe de quatre à six. Les deux critères à quatre rejets sont
donc dépassés. Pour le redémarrage Euler, le doublement couvre les cinq
configurations du témoin. Avec l’estimateur embarqué, le premier essai
s’arrête sans série après les 64 choix d’horizon du test. Cette sentinelle
ne permet pas d’attribuer l’arrêt à une cause unique ni de statuer sur les
quatre configurations suivantes.

Les trois tests longs marqués `ignored` signalent ces écarts par un échec.
Le nombre d’étages inférieur sur C5 ne justifie pas un changement du
réglage de référence.

### Profils complémentaires du même jour

Le lecteur `switches.py` donne un verdict global négatif. Sur le réseau
actif avec un maillage de 125 m et un pas initial de 4 s, les deux méthodes
acceptent six pas puis s’arrêtent à 24 s. Leurs erreurs normalisées au
plus petit pas admissible sont respectivement de 3,97 et de 38,89 pour un
seuil de 1. La contrainte de CFL inverse interdit de poursuivre le
raffinement. Sur C1 à 500 m, les deux méthodes échouent dès la reprise
Euler à l’instant zéro avec une erreur de 1,46.

Sur C1 à 200 m, les deux méthodes atteignent 14 400 s avec deux
changements de régime. Le doublement accepte 401 pas et en rejette trois.
L’embarqué en accepte 407 et en rejette sept. Les écarts de bilan massique
sont respectivement de 2,82 et 4,46 mg. Les intervalles de localisation
des changements se recoupent entre les deux calculs. Ce recoupement
n’établit pas une erreur absolue de datation par rapport à une mesure.

## Journée calme sur le 135, 20 décembre 2026

Le plafond de 300 s reste le cas de référence. Un essai complémentaire
porte le maximum adaptatif à 3 600 s sur une journée lente. Toutes les
frontières sont échantillonnées sur le même calendrier horaire et le
banc produit chaque état accepté. Le lecteur ne compare que les 24 dates
horaires communes. Les références à pas imposés de 150 et 75 s sont
identiques d’une campagne à l’autre, et vérifient le quart des seuils.

### Calculs de contrôle avec `fe2a512`

| Pas maximal en s | Estimateur | Pas | Étages | Simulation en s | Écart en Pa | Écart en kg/s | Écart de stock en kg |
|---:|---|---:|---:|---:|---:|---:|---:|
| 300 | Doublement | 288 | 1728 | 17,894 | 0,000289 | 0,0000000696 | 0,0002008 |
| 300 | Embarqué | 288 | 580 | 6,107 | 0,001455 | 0,0000001008 | 0,0010303 |
| 3600 | Doublement | 24 | 144 | 1,471 | 0,061526 | 0,0000025152 | 0,0402524 |
| 3600 | Embarqué | 24 | 52 | 0,565 | 0,319122 | 0,0000142311 | 0,1513949 |

Aucun pas rejeté. Les écarts sont les maxima face au pas de 75 s. Les
bilans à 24 h respectent le seuil de 1 g. Le contrôle utilise un seul
fil et un passage par estimateur et par plafond. La
[comparaison directe des moteurs à 300 s](../../benchmarks/d14-full-networks/README.md#comparaison-directe-sur-le-135-20-décembre-2026)
utilise deux fils et vingt paires.

### Répétitions au plafond de 3 600 s avec `fe2a512`

Même binaire release, un fil Rayon, deux CPU partagés sans affinité,
Core Ultra 7 155H. Une paire de chauffe est exclue. Les deux estimateurs
alternent ensuite en ordre doublement puis embarqué et ordre inverse.
Le 95e centile est la dix-neuvième valeur ordonnée sur vingt.
Toutes les trajectoires exportées sont identiques à celle du premier
passage de leur propre méthode.

| Estimateur | Temps mesuré | Médiane en s | 95e centile en s | Maximum en s | Sous 2 s |
|---|---|---:|---:|---:|---:|
| Doublement | simulation | 1,492 | 1,547 | 1,585 | 20/20 |
| Doublement | processus complet | 1,637 | 1,693 | 1,732 | 20/20 |
| Embarqué | simulation | 0,547 | 0,588 | 0,589 | 20/20 |
| Embarqué | processus complet | 0,693 | 0,729 | 0,745 | 20/20 |

Le processus complet inclut la production des sorties et l’écriture
du fichier d’échantillons. Le [relevé compact](../../benchmarks/d14-full-networks/mesures-fe2a512.json)
permet de recalculer ces statistiques sans solveur. Les mesures sur
poste partagé restent exploratoires et le protocole D14 à 300 s reste
hors budget. L’estimateur embarqué conserve les échecs du tube et des
bascules. Le calendrier horaire peut masquer des extrema entre deux
sorties. Le doublement reste le réglage de référence.

### Historique du 20 décembre 2026 avant la reprise finale

Avec le binaire à table préparée, le premier calcul de contrôle donnait
23,131 s pour le doublement et 8,352 s pour l’embarqué au plafond de
300 s, puis 1,989 s et 0,663 s au plafond horaire. Les compteurs et
les écarts au pas de 75 s coïncident avec ceux de la reprise finale.
Ses vingt paires à plafond horaire donnaient les valeurs suivantes.

| Estimateur | Temps mesuré | Médiane en s | 95e centile en s | Maximum en s | Sous 2 s |
|---|---|---:|---:|---:|---:|
| Doublement | simulation | 1,781 | 1,820 | 1,875 | 20/20 |
| Doublement | processus complet | 1,935 | 1,979 | 2,019 | 19/20 |
| Embarqué | simulation | 0,653 | 0,684 | 0,700 | 20/20 |
| Embarqué | processus complet | 0,806 | 0,855 | 0,869 | 20/20 |

### Rejeu partagé

Sur l’hôte, produire le fichier avec `measure_d14.py host --shared`
selon la [procédure D14](../../benchmarks/d14-full-networks/README.md).
Dans le conteneur de cette procédure, prendre deux CPU partagés, conserver
l’environnement de quota et la valeur de Rayon du lanceur. Chaque
sous-processus de calcul passe à un fil. Depuis `back`, utiliser le même
binaire pour toutes les expériences. Le répertoire des résultats doit être
neuf et hors dépôt.

```sh
E=../docs/science/validation/transient/b13
for n in 300 3600
do
  python3 -B "$E/run_d14.py" "$D14_BINARY" /results/step$n --host /results/host.json --adaptive-max "$n"
  python3 -B "$E/audit.py" d14 /results/step$n --adaptive-max "$n"
done
python3 -B "$E/repeat_hourly.py" /results/step3600 /results/paired.jsonl --binary "$D14_BINARY"
python3 -B "$E/repeat_hourly.py" /results/step3600 /results/paired.jsonl
```

La dernière commande vérifie le journal et recalcule les statistiques
sans lancer le solveur. Un journal tronqué, une empreinte modifiée ou
un plafond incompatible entraînent un refus.
