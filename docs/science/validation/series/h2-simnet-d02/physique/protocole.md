# R12, reconstruction causale guidée par la topologie

Le scénario nominal `down` a déjà fait l’objet de D02 et d’un essai de
sensibilité. Ce calcul est un diagnostic rétrospectif. La définition des
prédicteurs, leur ajustement et la calibration des intervalles utilisent
uniquement les données autorisées et le schéma statique. Les cibles réservées
sont ouvertes seulement après vérification des empreintes des prédictions.

## Relations et données

Le script d’export MATLAB et les connexions Simscape du nominal `down`
identifient PS2 et PS7 de part et d’autre de la source 239. Sa commande est
la rampe 241, −0,3 MPa initialement, slope de −10 Pa/s à partir de 10 s.
Prédire PS2 en ajoutant à PS7 l’opposé de cette commande. La relation suppose
la commande effectivement appliquée et l’origine temporelle connue. Vérifier
sur la calibration que le quantile à 95 % des écarts absolus reste inférieur
à trois écarts-types du bruit combiné des deux capteurs. Si non, refuser de
produire des résultats pour ce schéma. Calibrer la bande de PS2 sur les
résidus des secondes 2 800 à 3 999, sans régression de la commande.

MFS4 mesure la sortie du réseau en amont de P6. Deux approximations du débit
reposent sur une perte de pression quadratique en régime lent. La première
utilise les bornes PS10 et PS5 de P6 et la seconde la chaîne amont P4 + P7,
avec PS3 et PS12 d’un côté et PS4 et PS9 de l’autre. Les paires de capteurs
du second prédicteur sont sur les mêmes nœuds. Pour chaque conduite ou
chaîne, la racine de la différence des carrés de pression est calculée après
moyenne glissante causale des pressions sur 61 secondes, à fenêtre réduite
après la lacune de données. Le filtre atténue le bruit additif et privilégie
la précision durant les régimes lents. Les pentes et les niveaux sont
empiriques. Les températures, le gaz effectif, les soutirages latéraux et
les effets d’accumulation ne sont pas résolus par cette approximation.

Ajuster deux régressions affines séparées, une par prédicteur de perte de
pression, de 600 à 2 799 s. Les observations visibles de calibration montrent
un régime lent après environ 600 s. Chaque pente doit être positive et chaque
prédicteur de pression doit être orienté dans le sens nominal du débit. La
prédiction centrale est la moyenne des deux ajustements à poids égaux.

## Incertitude et notation

Pour MFS4, l’échelle de l’erreur combine en quadrature l’écart-type déclaré
de la cible, la moitié du désaccord des deux prédictions et l’erreur type du
jackknife sur la prédiction moyenne. Le jackknife retire successivement
chacun des 11 blocs contigus de 200 s dans l’ajustement. Ces longueurs
excèdent la fenêtre du filtre causal. Le calcul du jackknife se prolonge sur
les prédicteurs hors de la plage de régression. La bande est cette échelle
multipliée par le quantile absolu supérieur au rang `ceil(0.95 * (n+1))`
des résidus normalisés des secondes 2 800 à 3 999. Cette règle est
empirique en présence de dépendance temporelle et de changement de régime.

Les statuts suivent les prédicteurs utilisés. Pour MFS4, signaler si l’une
des pertes de pression filtrées sort du min-max d’ajustement. Pour PS2,
signaler si PS7 sort du min-max de calibration, ou si la commande dépasse
la plage couverte par la calibration. La commande déterministe reste valide
sous l’hypothèse fixée sur le modèle. Aucun seuil d’extrapolation ne modifie
les effectifs. Signaler séparément la proportion hors support des seuls
capteurs pour PS2. Refuser les grilles incomplètes, données invalides,
canaux inattendus, inversions de la chute de pression à l’évaluation ou
pentes incompatibles. Interdire l’ouverture des cibles avant la prédiction.

La référence est la dernière mesure de chaque cible à 3 999 s. Sceller le
protocole, le code, les entrées, les CSV et le modèle avant la notation.
Utiliser la grille complète de 5 000 à 19 999 s du score D02, 15 000
instants et un score par canal. Succès si la MAE est strictement sous le
maintien et si au moins 90 % des observations sont dans la bande. Rapporter
la demi-largeur moyenne, médiane et p95, l’erreur p95 et les statuts. En cas
d’échec, conserver le résultat et l’absence de qualification. Une réussite
en développement requiert encore une série indépendante compatible et
réservée avant tout calcul.
