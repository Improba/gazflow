# Résolution numérique stationnaire et transitoire

Le [noyau](../../../back/crates/gazflow-core/src/options.rs) et les
[préréglages d’étude](../../../back/crates/gazflow-study/src/config.rs)
sélectionnent par défaut Euler implicite avec doublement du pas en
transitoire. Les essais TR-BDF2 sélectionnent `integrator = "tr_bdf2"`.
Les deux intégrateurs partagent les mêmes [équations de conduite](02-pipe.md).
Les [conventions](00-conventions.md#options-sérialisées) donnent les
réglages et les tolérances par défaut.

Le résultat stationnaire publie l’équation d’état réellement employée, sa composition et les paramètres des gaz parfaits ou pseudo-critiques. Le solveur compare l’identité déclarée dans l’estampille à celle de l’évaluateur. Avec une table, ses données doivent provenir de la même équation et des mêmes paramètres que la référence directe. Le test `steady_eos_stamp` exerce une étiquette GERG erronée et deux gaz parfaits de constantes massiques différentes.

## État et assemblage

Le modèle L4 couvre un gaz homogène isotherme, des conduites, des résistances, des
conduites courtes et des vannes à état donné. La température, la loi de frottement
et le mode d'évaluation de l'EOS sont fixés pour toute la résolution. Un appel
initial exige une pression prescrite par composante passante. Le débit aux nœuds
à pression prescrite se déduit du bilan. Aux autres nœuds, l'injection prescrite
est positive vers le réseau et nulle par défaut. Les pressions sont absolues.

Les nœuds reliés par des organes sans perte partagent une inconnue de pression.
Les autres inconnues sont la pression intérieure des conduites maillées et un
débit massique par maille ou résistance. Une conduite utilise une maille par
défaut. Une longueur maximale découpe chaque conduite en mailles de même
longueur et du même différentiel d'altitude. Après résolution, les équations de
bilan reconstituent les débits des organes contractés dans un arbre couvrant.
Si le groupe fixe une pression, son nœud d'ancrage est la racine de l'arbre.
Sinon la racine est le nœud dont la somme des modules des flux aux ports
externes et de l'injection prescrite est la plus grande. L'identifiant
départage les égalités. Le résidu du bilan de groupe reste ainsi à un
nœud participant au transport et le branchement d'un terminal au repos
conserve son débit nul.
La circulation indéterminée portée par chaque corde sans perte est fixée à zéro
et signalée.

Les clapets, régulateurs en service et vannes à Cv ouvertes ajoutent chacun
un débit massique et une équation locale. Une fermeture imposée retire le lien
du graphe passant et impose un débit nul. Un by-pass idéal déclaré contracte
ses deux nœuds, puis ses bornes directionnelles sont vérifiées sur le débit
reconstitué. Un organe actif dont les ports sont déjà dans le même groupe
porte un débit nul et est signalé.
[Lois locales des organes](03-elements.md)

Une station à l'arrêt retire le lien du graphe passant et annule les deux
flux de frontière. Le by-pass natif garde un clapet directionnel. La vanne
ouverte du catalogue GasLib impose l'égalité des pressions et admet un débit
signé dans les bornes du lien et du sens sélectionné par le CDF. Un état
hydraulique qui dépasse ces bornes est marqué `OutsideEnvelope`. Les deux
passages restent dans le système pour restituer leur débit et vérifier les
partages.
La commande d'une station retenue occupe la ligne de son débit d'entrée.
Les inconnues et équations internes de la configuration sont numérotées après
les débits réseau. Leur structure CSC reste fixe lorsque la loi change de
branche. Les dérivées locales sont calculées par blocs duals de huit voies.
Le bilan d'aspiration compte le débit d'entrée et celui de refoulement le débit
de sortie. Lorsque le combustible est fourni à un troisième nœud, son débit
est compté à ce nœud. La reconstruction des débits contractés emploie les
mêmes contributions. Les débits publiés dans le tableau des liens restent
orientés et correspondent au port d'entrée d'une station. Son rapport
détaille les deux ports et le combustible. Un chemin externe sans perte qui
place les ports dans le même groupe fait rejeter une compression active ou
un by-pass de débit indéterminé. Si la pression prescrite sur ce groupe
impose l'arrêt automatique d'une station sans by-pass interne, le débit
passe par le chemin externe. La dernière Jacobienne en forme stationnaire
est vérifiée avant de restituer un point avec station. Un contrôle des sens de
variation autorisés par les clapets et les vannes ouvertes de station détecte
les circulations impliquant un by-pass à pressions égales, y compris si tous
les débits calculés sont nuls à la frontière entre deux modes.
[Commandes et bilans de station](04-station-control.md)

La référence de pression est la plus grande pression prescrite. La référence
de débit est le plus grand module d'injection parmi les groupes contractés,
avec un plancher de 1 kg/s. Les pressions et débits sont divisés par ces
références. Les lignes hydrauliques des conduites sont divisées par le carré
de la pression de référence. Les lignes de résistance sont divisées par la
pression de référence et les bilans par le débit de référence.

La structure utilise un appariement équations-inconnues avant la
factorisation. La Jacobienne est stockée en colonnes comprimées. Les
dérivées hydrauliques utilisent trois voies duales locales, pression d'origine,
pression de destination et débit. Les bilans linéaires utilisent leurs
coefficients d'incidence exacts. La requête choisit un assemblage séquentiel
par défaut ou parallèle. L'évaluation parallèle des mailles écrit dans
des emplacements individuels, puis les contributions sont sommées dans le même
ordre pour tous les nombres de fils. L'analyse symbolique COLAMD de la LU
creuse est réutilisée par l'initialiseur, Newton et la continuation. Une
nouvelle résolution reconstruit actuellement la structure et son analyse.

En stationnaire, `TimeTerm::Steady` laisse les équations sans terme temporel.
En transitoire, `TimeTerm::Implicit` fournit à chaque maille les contributions
de l’historique pour l’étage courant.
[Assemblage](../../../back/crates/gazflow-core/src/assembly/system.rs)
[Conduites et frottement](02-pipe.md)

## Initialisation, Newton et continuation

L'initialisation froide linéarise les équations de perte autour de la pression
de référence avec une variable de pression au carré. La résistance au débit
est issue d'une sécante symétrique aux débits de référence opposés, avec une
pente minimale adimensionnelle de `1e-8`. Elle reste définie pour une loi
strictement quadratique ou une perte fixe. Pour une perte fixe, la sécante
est centrée à l'origine afin que l'initialiseur à débit nul et pressions égales
n'impose aucun signe arbitraire. Newton évalue ensuite la loi exacte de
la chute signée. Une estimation négative de
pression au carré ramène la variable à la pression de référence. Les
pressions et débits d'une étude voisine peuvent être fournis par identifiant.
Les données manquantes reprennent l'état froid et les pressions prescrites
restent prioritaires. Une tentative chaude en échec déclenche une reprise
froide dans le budget d'itérations disponible. Avec des organes actifs, la
continuation pseudo-transitoire est tentée sur l'état chaud avant la reprise
froide, afin de laisser une zone provisoirement bloquée changer de mode.

Newton cherche un pas pour diminuer `½‖F‖²₂` sur les équations mises à l'échelle.
La recherche d'Armijo emploie le coefficient `1e-4` et divise le pas par deux
jusqu'à 32 fois. Un pas décroissant en pression garde 1 % de marge avant le
plancher. Celui-ci vaut le dixième du minimum entre 10 Pa et la plus petite
pression prescrite. Les évaluations qui sortent du domaine du gaz sont
rejetées par la recherche linéaire.

Pour les organes actifs, Newton utilise Fischer–Burmeister loin de l'équilibre
et la forme par minimum, ou projection, près de la solution. Le seuil
`ncp_switch_residual` s'applique au maximum des normes relatives de résidu et
de bilan, avec une valeur par défaut de `1e-4`. Une singularité numérique
déclenche un essai de l'autre dérivée généralisée au même état. Le changement de
forme conserve la structure CSC et l'analyse symbolique. Toute publication
revérifie les équations en minimum, y compris si une tolérance demandée plus
large autoriserait déjà l'arrêt sur Fischer–Burmeister.

Newton utilise le budget d'itérations de la requête. Une recherche linéaire
en échec ou trois pas consécutifs qui réduisent le carré de la norme du résidu
de moins de 0,1 % déclenchent la continuation si le budget le permet.

Sur un pas implicite avec une continuité demandée à 64 epsilon ou moins,
le résidu et le bilan peuvent déjà respecter leurs tolérances alors que le
dernier pas de Newton reste trop grand. La recherche linéaire ne compare
plus alors que des arrondis. Newton prend le pas complet si le résidu et le
bilan restent sous leurs tolérances après lui, puis recalcule une direction.
**Les trois critères d'arrêt ne changent pas** : ce pas n'est jamais accepté
comme solution, et trois pas sans progrès arrêtent toujours le calcul.

La continuation ajoute aux bilans des nœuds libres un stockage fictif
`(p* − p*ancien) / Δτ`, avec pression normalisée `p*` et pas numérique
`Δτ`. Le pas initial vaut 1. Un succès qui réduit le résidu stationnaire
multiplie le pas par quatre et déclenche un nouvel essai sans stockage. Avec
des organes actifs, un sous-pas peut aussi être accepté si la pression se
déplace réellement et que le mérite stationnaire reste constant à l'arrondi
près. Une zone chargée derrière un régulateur momentanément fermé peut ainsi
atteindre l'ouverture avant que le résidu stationnaire baisse. Un rejet restaure l'état précédent et divise le pas par quatre. Huit rejets
consécutifs ou l'épuisement du budget global terminent la continuation.
Seules les équations sans stockage fictif certifient l'état publié.
[Newton](../../../back/crates/gazflow-core/src/steady/newton.rs)
[Continuation pseudo-transitoire](../../../back/crates/gazflow-core/src/steady/ptc.rs)

## Critères et diagnostics

L'estampille contient les tolérances, le modèle et le régime EOS. La fiche de
fermeture du résultat enregistre la composition, la température, le frottement
effectif, la viscosité prescrite le cas échéant, le réglage de maillage, le
seuil d'avertissement de vitesse, le mode d'assemblage et les paramètres de
la table utilisée.

- Le maximum des résidus hydrauliques mis à l'échelle respecte `1e-8` par défaut.
- Le bilan d'un nœud libre est rapporté à la somme du module de son injection
  et des modules des débits qui lui sont incidents, avec un plancher à
  `1e-3` de la référence de débit. Son maximum respecte `1e-12` par défaut.
- La norme maximale du pas, rapportée à la plus grande valeur entre 1 et le
  module de la variable normalisée, respecte `1e-8` par défaut. Ce critère
  porte sur une direction de Newton réellement calculée. L'état initial d'une
  étape n'est jamais déclaré convergé avant qu'une direction ait été résolue et
  que la norme de son pas complet respecte le critère, même si ses résidus
  passent déjà. Un démarrage à chaud déjà convergé coûte donc une résolution
  de contrôle, sans itération comptée, sauf si la correction transitoire
  décrite ci-dessous est acceptée.
  **Écart connu (décembre 2026).** Après une mise à jour, le code compare
  au critère le pas effectivement pris, éventuellement raccourci par la
  recherche linéaire, et non le pas complet de la direction suivante. Exiger
  le pas complet fait échouer deux essais à tolérance serrée
  (`transient_filling_exact`, `1e-11` ; `transient_mass_carry`, `2e-13`) :
  les résidus y sont à `1e-14`, mais la correction complète reste à
  `1,2e-11` (au-dessus de `1e-11`) au niveau de l'arrondi, et la recherche
  linéaire la réduit à `1e-15`. Le critère amorti y certifie donc une
  précision que la correction de Newton n'atteint pas. La règle à retenir
  (pas complet strict, ou plancher d'arrondi explicite) reste à décider.

`IllPosed` identifie les données ou objets incompatibles (par exemple une
conduite dont le dénivelé entre ses nœuds dépasse la longueur, champ
`elevation_m`), les composantes
initialement sans pression et les défauts de rang structurel.
`NotConverged` joint la raison, le nombre d'itérations et le nom de la pire
équation évaluée. Lorsqu'un résidu est disponible, le rapport donne sa valeur
signée avec son unité et sa magnitude adimensionnée. Un bilan physique reste
en kg/s même lorsque sa ligne est occupée par un ancrage de pression. Le
résidu de cet ancrage est alors une grandeur distincte en Pa. Au moment
d'un échec de factorisation, le diagnostic distingue le rang structurel des
entrées non nulles de l'échec du pivotement numérique.
Seule une solution vérifiée expose les pressions et les
débits. Le résultat inclut le débit volumique de référence et les indicateurs
de vitesse, Reynolds, Darcy et Mach par maille.

Après un changement explicite de la topologie, une zone nouvellement isolée et
sans injection peut conserver la dernière pression à l'un de ses nœuds.
L'appel de continuation enregistre les ancrages et signale les zones
concernées. Le solveur initial exige toujours une pression prescrite par
composante de la topologie déclarée.

Pendant Newton, le graphe des dépendances de pression est reconstruit aux
itérés acceptés à partir des dérivées locales. Une équation dépendant de deux
pressions les relie. Une équation dépendant d'une seule pression fournit une
référence de ce côté. Une zone sans référence, sans injection et sans débit
significatif traversant sa frontière conserve une pression de l'itéré
précédent. L'ancrage remplace une ligne du solveur et le bilan de masse
original reste vérifié avant publication. Il disparaît si la zone retrouve
une référence. Une zone avec demande qui se ferme provisoirement peut se
rouvrir pendant Newton ou la continuation.

Les modes d'organe sont lus sur l'état obtenu. Deux régulateurs sur les mêmes
points contractés et à la même consigne sans statisme ont un partage
indéterminé si l'un peut céder du débit et l'autre le recevoir à pressions
inchangées. Ce contrôle s'applique aussi quand une conduite alimente leur
amont. Le diagnostic nomme les branches. Des plafonds qui fixent chacun un
débit restent admissibles. Une limite technique violée sur un point qui
résout sa consigne reste visible dans le mode et l'avertissement de l'organe.

Les tests comparent la Jacobienne complète aux différences finies, vérifient
la positivité du pas, le résidu après continuation, la reproductibilité
parallèle, l'invariance d'orientation et le bilan de 1 000 petits réseaux
maillés. [Tests stationnaires](../../../back/crates/gazflow-core/tests/steady_l4.rs)

## Bancs GasLib

Le banc `steady_gaslib` charge les topologies avant la mesure et chronomètre la
résolution complète, y compris la préparation structurelle, l'analyse symbolique
et la production des diagnostics. Il compare un calcul à froid et un calcul
voisin avec les débits de sortie augmentés de 1 % et l'état froid en
initialisation. La température vaut 288,15 K. Le gaz est du méthane pur évalué
par GERG direct ou par une table en pression construite hors mesure, de 1 à
250 bar absolus avec 121 nœuds. Le frottement est Colebrook-White dans les deux
régimes. Le banc de performance utilise ainsi ses propres fermetures pour
GasLib-135, dont il reprend la topologie réduite et les conditions du cas V4.

Pour GasLib-582, le banc conserve les organes passifs et impose 60 bar absolus
par composante. Chaque sortie non ancrée prélève 0,02 kg/s. Le banc GasLib-4197
charge [un scénario passif vérifié indépendamment](../validation/benchmarks/gaslib4197-passive/README.md)
qui impose une seule pression par composante, conserve les six pertes fixes
traversées et contrôle les limites publiées. Les trois bancs sélectionnent
l'assemblage parallèle avec quatre fils Rayon, comme le script CI. Les
mesures ci-dessous sont effectuées localement sur un Intel Core Ultra 7 155H
(x86-64), sous Rust 1.88 dans Docker.

```sh
RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- \
  --noplot --warm-up-time 0.1 --measurement-time 0.5 --sample-size 10
```

| Réseau | GERG direct froid / chaud | GERG tabulé froid / chaud | Itérations froid / chaud |
|---|---:|---:|---:|
| GasLib-135 | 6,49 / 3,97 ms | 5,20 / 2,22 ms | 6 / 2 |
| GasLib-582 | 12,38 / 7,13 ms | 7,38 / 4,96 ms | 5 / 2 |
| GasLib-4197 | 77,46 / 51,24 ms | 41,67 / 42,83 ms | 4 / 2 |

Les temps froids en évaluation directe et tabulée sont sous les cibles de
10, 50 et 300 ms pour les trois scénarios mesurés. Sur la même machine
avec huit cœurs physiques (six P, deux E, sans frère SMT sélectionné),
GasLib-4197 donne 76,10 / 42,00 ms en direct et 46,92 / 36,98 ms en table,
à froid puis à chaud. Ces médianes caractérisent deux configurations locales.
Pour GasLib-135 en GERG direct, la
comparaison entre une et 32 mailles égales par conduite donne un écart maximal
relatif de pression de `2,2364e-6` et un écart maximal absolu de débit de
`2,6854e-4 kg/s` aux sorties de conduites. Le maillage à une maille conserve
donc la précision requise dans ce scénario stationnaire isotherme.

Le scénario synthétique initial de GasLib-4197 est conservé comme cas rejeté. Son
ancrage du nœud isolé `sink_178` à 60 bar absolus contredit le plafond publié de
47,01325 bar absolus. La vérification unitaire de la borne démontre donc
l'incompatibilité du scénario complet avec les limites déclarées. Sur les seules
équations hydrauliques, le calcul nominal stagne à un résidu maximal de `5,234e-4`
malgré un bilan relatif inférieur à `7,2e-15`, en direct comme en table.

Le diagnostic hydraulique séparé balaie des facteurs de demande 0, 0,01, 0,1, 0,25,
0,5 et 1. Le réseau complet échoue à tous ces points. La composante de
`pipe_1708`, dont l'équation a le plus grand résidu global à pleine charge,
comprend 886 nœuds et 905 liens. Isolée avec la même frontière et les mêmes
soutirages, elle converge aux six points. À pleine charge les deux régimes
donnent 59,32 à 60,86 bar absolus en six itérations à froid.

Dans la composante de `resistor_20` (776 nœuds, 826 liens), les 64 branches de
pression orientées convergent dans une préparation auxiliaire. Tous les
points obtenus violent la direction du débit d'au moins une résistance et
des plafonds nodaux. La recherche ne démontre pas l'infaisabilité hydraulique
de la composante. [Certificat et résultats des 64 branches](../validation/diagnostics/gaslib4197-fixed-loss-branches/README.md)

Pour reproduire le diagnostic, ajouter `GAZFLOW_L4_STEADY_DIAGNOSTIC=4197`
à l'environnement du banc dans Docker. Les valeurs `4197-pipe` et
`4197-resistor` restreignent ce diagnostic à chacune des composantes.
La commande de mesure normale utilise les conditions bornées du nouveau
banc et conserve tous les éléments passifs.

[Cas GasLib-135 réduit](../validation/cases/v4_pandapipes_gaslib135/README.md)
[Procédure et cas du banc](../../../back/crates/gazflow-io/benches/steady_gaslib.rs)

## Pression et stock en fin de pas

Pour chaque nœud borné et chaque fin de pas acceptée, le [bilan du moteur](../../../back/crates/gazflow-core/src/transient/balance.rs) évalue les marges disponibles en pascals. La marge basse vaut $p-p_{min}$ et la marge haute $p_{max}-p$, avec des pressions absolues. La plus petite sur toutes les bornes est conservée avec le nœud, la borne, la pression et l’instant. Elle peut se trouver sur un autre nœud que la plus faible pression du réseau.

Une marge strictement négative compte pour un dépassement brut. Plusieurs dépassements simultanés ne comptent qu’un pas. Le bilan conserve aussi la pire marge du premier pas en dépassement. À égalité, la première date prévaut, puis l’identifiant du nœud dans l’ordre lexical et la borne basse. Les seuils de décision propres à une recette restent distincts. La couverture dénombre les fins de pas complètes, partielles et manquantes sur les seuls nœuds avec au moins une borne. Sans borne elle est indisponible. Le nombre de nœuds bornés est fourni séparément.

L’état initial, les essais rejetés et les étapes internes sont exclus. Un pas accepté non publié contribue au bilan. Aucun franchissement continu n’est localisé par ce mécanisme. Une marge positive sur un horizon interrompu ne renseigne pas sur la suite. Les anciens résultats sans ce bilan restent lisibles. Le stock est suivi indépendamment en kg. L’interface chiffre le creux sous le minimum publié seulement si la couverture de stock est complète et les sorties disponibles.

Le [test comparatif](../../../back/crates/gazflow-server/tests/api_v2/extended.rs) impose une pression de 50 à 49,4 puis 50 bar abs en 120 s. Avec une borne basse à 49,7 bar abs, les cinq fins de pas de 40 à 80 s sont en dépassement, avec −0,30 bar à 60 s. Une sortie à 120 s suffit pour relire le bilan. [Contrôle de la CLI sur GasLib-11](../../quickstart.md#calculer-en-ligne-de-commande) · [Effet du calendrier sur les minima](../validation/transient/b13/pointes/minima.md).

## Budget D14 sur les réseaux complets

Le [service transitoire](../../../back/crates/gazflow-study/src/transient.rs) accepte la table de pression du banc par choix explicite. La fermeture est isotherme et la composition constante. Les 121 nœuds de pression couvrent 0,1 à 25 MPa absolus. La même table sert à l’initialisation hydraulique et au transitoire. Les conditions normales et la sélection automatique du maillage gardent l’évaluation directe. L’empreinte de l’étude inclut la grille. Hors de la grille, la tangente prolonge la courbe. [Comparaison du calcul direct et de la table sur la CLI](../validation/transient/b13/pointes/campagne/cli.md).

Au 21 décembre, une simulation en 5 à 10 s ou moins convient pour la journée calme du 135 à 300 s par pas. Le budget de 2 s est conservé comme repère historique d’optimisation. Sur le même maillage, la [série avec régulation temporelle](../validation/transient/b13/pointes/campagne/README.md) vérifie les écarts aux heures communes. Les [minima sur des grilles différentes](../validation/transient/b13/pointes/minima.md) exigent un contrôle distinct.

Le tableau rassemble les relevés historiques. Chaque résultat dépend du
scénario, de la version et du poste. Les [chronométrages les plus récents](../validation/benchmarks/d14-full-networks/README.md)
documentent séparément les comparaisons à scénario et pas inchangés.

La campagne initiale utilise un Intel Core Ultra 7 155H (x86-64),
six cœurs Performance et deux cœurs Efficient épinglés, Rust 1.88
dans Docker et IPOPT 3.11.9 pour NoVa. Le banc contrôle les inventaires
des fichiers GasLib complets avant et après conversion. Les durées
stationnaires sont les médianes de cinq résolutions à froid. Elles
incluent la préparation et la résolution, avec import et construction
de la table hors mesure. Les temps au rejet servent uniquement au
diagnostic. Les mesures sur les variantes passives ou réduites figurent
dans la section précédente. [Protocole, commandes, inventaires et relevés D14](../validation/benchmarks/d14-full-networks/README.md)

| Cible du §5.3 | Nœuds / arcs | Budget | Périmètre et résultat |
|---|---:|---:|---|
| Stationnaire isotherme GasLib-135 | 135 / 170 | < 10 ms | Nomination publiée, 29 stations en by-pass. 6,660 ms au premier passage, 18,870 et 28,537 ms aux reprises sous forte charge. |
| Stationnaire isotherme GasLib-582 | 582 / 609 | < 50 ms | Nomination publiée, cinq stations en service. Échec, rang structurel 574/575 après 178 ms. Synthétique complet à commandes distinctes, 29,417 ms au premier passage et 107,773 ms lors de la reprise sous charge. |
| Stationnaire isotherme GasLib-4197 | 4 197 / 4 466 | < 300 ms | Relevé antérieur à la prise en compte des pertes fixes de détendeur sans débit de référence. Nomination publiée, commandes CDF imposées. Échec de préparation faute de débit de référence pour les pertes terminales des détendeurs (donnée absente du format GasLib, densité commune déclarée par le banc et non publiée), 151 ms au rejet. Synthétique avec données de pertes déclarées, échec de convergence après 4,118 s. |
| Stationnaire thermique et qualité GasLib-582 | 582 / 609 | < 500 ms | Deux recettes, échange avec le sol, stations en service. Échec du calcul hydraulique à froid, 552 ms jusqu'au rejet. Synthétique complet après correction de la récupération des débits, cinq résolutions convergées, médiane 28,619 s. Budget dépassé. |
| Transitoire contrôlé 24 h GasLib-135 | 135 / 170 | < 2 s | Nomination publiée, 3 533 cellules, 288 pas acceptés sans rejet. Premier passage à 81,077 s avec 5 184 factorisations. La contraction des dérivations ramène ce nombre à deux. Budget dépassé lors de cette campagne. |
| Transitoire contrôlé 24 h GasLib-582 | 582 / 609 | < 10 s | Nomination publiée, échec de l'initialisation stationnaire après 663 ms, rang structurel 1 810/1 811. Le synthétique complet achève les 24 h en 189,532 s avec 896 cellules. Budget dépassé. |
| Transitoire contrôlé 24 h GasLib-4197 | 4 197 / 4 466 | < 120 s | Relevé antérieur à la prise en compte des pertes fixes de détendeur sans débit de référence. Nomination publiée, mêmes commandes CDF. Initialisation rejetée faute de débit de référence pour les pertes de détendeur, après 126 ms. Variante synthétique, échec de convergence de l'initialiseur après 10,042 s. |
| N−1 complet, GasLib-582 | 582 / 609 | < 20 s à chaud | Nomination publiée. Le nominal échoue et prive la campagne du démarrage à chaud. Tous les 641 cas ont un résultat, dont 96 isolements, 8 impossibilités prouvées et 537 non résolus. Campagne diagnostique à froid de 42,450 s sur huit fils sous charge, 59,761 s sur quatre fils. Synthétique à chaud, 22,803 s avec 259 isolements et 382 cas non résolus. |
| NoVa, GasLib-135 | 135 / 170 | < 5 s | Nomination publiée, conditions physiques du banc D14, une configuration examinée, point faisable rejoué. L'étude de nomination de référence, au gaz parfait et avec l'ancre couvrant le combustible, reste `not_found` ([nominations complètes](../validation/nominations/README.md)). 3,892 s sur quatre fils, puis 6,564 s sur huit fils sous forte charge. Cible non confirmée. |
| État du gaz tabulé, Z et dérivées | Objet EOS | < 0,2 µs | 0,111 µs en pression, 0,088 µs en pression-température monosource, 0,058 à 0,130 µs pour les splines isothermes locales. Binaire thermique 0,151 puis 0,304 µs, cible non confirmée. Ternaire thermique public 0,874 et 0,898 µs aux dernières reprises, hors budget. GERG direct complet 1,585 / 5,364 / 14,302 µs pour 1, 5 et 21 constituants. Mesures sur un cœur du même poste. |

Les transitoires de ce tableau utilisent TR-BDF2 avec un contrôle adaptatif de 60 à
300 s et des mailles d'au plus 2 km. Le profil initial du GasLib-135 complet
repère un coût inclusif de 48,1 % pour la fermeture locale à
l'assemblage et de 11,9 % pour la factorisation numérique LU.
Les reprises sous forte charge rendent visible la dispersion du poste
local. [Profil 135](../validation/benchmarks/d14-full-networks/README.md#profil-du-transitoire-intégral-135) · [Mesures EOS](01-gas.md#coût-dévaluation) · [Détail des tables thermiques](01-gas.md#tables-thermiques-locales-à-plusieurs-sources)

Les essais suivants sur le 135 répondent à deux questions différentes.

* À pas maximal de 300 s avec doublement, la [comparaison directe D14](../validation/benchmarks/d14-full-networks/README.md)
  mesure l’effet conjoint de la table préparée et de la réutilisation des
  tableaux de travail entre `16bf133` et `fe2a512` sur deux fils. Les 42
  exécutions conservent les 288 pas, les 1 728 étages et les empreintes des
  résultats. Le budget de 2 s reste dépassé. Les deux campagnes précédentes
  isolent chaque modification sur le même poste partagé. Leurs gains ne
  s’additionnent pas.
* Les [essais temporels B13](../validation/transient/b13/README.md) changent
  le contrôleur ou son pas maximal. Le plafond de 3 600 s sur la journée
  calme ramène le calcul à 24 pas. La comparaison aux pas imposés de 150
  et 75 s porte sur 24 dates communes. Elle ne contrôle pas les extrema
  intermédiaires et ne qualifie pas le budget de la campagne à 300 s.

## Premier pas transitoire Euler

Le pas Euler implicite utilise le même maillage que l'état stationnaire. Il associe un débit à chaque point de conduite et réutilise les lois algébriques des organes. Les équations de continuité aux points internes appartiennent aux mailles. Celles aux ports réseau décomptent les débits signés d'entrée et de sortie. Une pression de frontière est imposée au pas courant. Les anciennes masses volumiques restent celles de l'état accepté. Après fermeture d'une vanne, le volume d'une conduite isolée fournit la référence de pression par son bilan de masse.

Une zone sans conduite et sans pression imposée peut se retrouver isolée
par des organes fermés. Si elle ne porte aucun soutirage, ses bilans
ne fixent plus son niveau de pression. Le solveur conserve la pression
de début de pas `pⁿ` dans les limites imposées par l’ouverture des organes
d’entrée et de sortie. Il remplace la ligne de bilan d’un seul nœud par
`p = pⁿ + δ`. Les lois à débit nul étant affines en pression, le solveur
déduit la correction `δ` de leurs limites d’ouverture à chaque itéré.
Avant publication, il vérifie encore le bilan physique du nœud ancré.
L’ancrage ne crée aucune masse.

En présence d’un soutirage derrière un régulateur fermé, l’ensemble actif
courant n’admet pas de solution. Sur le diagnostic « zero Jacobian column »,
le pas tente la continuation pseudo-transitoire. L’état accepté vérifie
les équations implicites sans stockage fictif. [Contrat de régulation](../../../back/crates/gazflow-core/tests/regulation_contract.rs) · [Newton](../../../back/crates/gazflow-core/src/steady/newton.rs)

Le [calcul de `TransientState::linepack_kg`](../../../back/crates/gazflow-core/src/transient/study.rs) évalue le stock à l’instant zéro avec les densités du profil de départ. Sur chaque conduite de section A et de longueur L divisée en N mailles uniformes, la contribution d’une maille vaut A (L/N) (ρ gauche + ρ droite) / 2. La densité d’un même point peut différer selon le côté de la maille lors du transport de mélanges ou de chaleur. La somme couvre toutes les conduites, y compris les conduites isolées.
Un profil manquant rend le total indisponible. Le [test du stock initial](../../../back/crates/gazflow-core/src/transient/balance/tests.rs)
contrôle les interfaces à densités distinctes. Le calcul du bilan ne réévalue pas le gaz et ne modifie ni les équations ni les critères d’acceptation.

Le stock publié au départ et [à chaque pas](../../../back/crates/gazflow-core/src/assembly/system/transient.rs)
utilise la même somme compensée de Neumaier. À chaque addition, un second
accumulateur conserve la partie perdue par arrondi. On l’ajoute une fois
au total en fin de parcours. Ainsi, dans le [test au repos](../../../back/crates/gazflow-core/tests/transient_network.rs),
subdiviser la conduite uniforme en 128 mailles conserve le stock de la
maille unique au bit près. La division par 128 est exacte dans ce test.
Sur la [trajectoire maillée de référence](../../../back/crates/gazflow-core/tests/transient_reference.rs),
le test conserve les trois relevés historiques en additionnant les masses
dans l’ordre initial des conduites. Pour vérifier le stock publié aux 33
instants, il multiplie chaque masse de cellule déjà arrondie par 2⁵².
Sur cet exemple, les 31 valeurs sont comprises entre 1 kg inclus et 2²⁰ kg
exclus. Après multiplication, chacune est donc un entier. Leur somme exacte
tient sur 77 bits. Le test arrondit une seule fois ce total en double
précision puis rétablit l’unité en divisant par 2⁵². Il exige l’égalité
exacte avec le stock publié, en assemblage séquentiel et parallèle.

Le [contrôle sur 4 197 nœuds](../validation/transient/c05/pilotage42/README.md#stock-publié)
recompose le bilan par différence de deux stocks et du cumul des échanges.
Il vérifie le résultat exporté avec une arithmétique distincte. Il reste
tributaire des densités et des échanges calculés par le moteur.

Le pas fournit la variation du stock, la masse traversant les frontières après déduction du combustible et le défaut de leur identité discrète. Le rapport contrôle aussi le résidu de continuité par maille avec la tolérance de bilan. Son échelle relative utilise les deux stocks divisés par le pas et les modules des débits de port. Le défaut dimensionnel reste disponible en kg/s. L'assemblage conserve les colonnes creuses d'origine et ajoute un débit de sortie par conduite. Les deux résidus de la maille s'obtiennent avec quatre voies de dérivation automatique.

Pour une maille inertielle, le pas doit dépasser `Δx/(2 Λ)`, où `Λ` est le plus petit module des vitesses caractéristiques aux deux ports. Pour l'Euler isotherme avec transport convectif, `Λ = c − |v|` au port, avec `c² = (∂p/∂ρ)_T`, ou `c² = dp/dρ_s` le long de l'isentrope de chaque port avec `pipe_storage: isentropic`, ou la célérité adiabatique `c_s(p, T_réf)` de l'EOS, la plus rapide possible, avec `pipe_storage: thermal_relaxation` (le contrôle subsonique `|v| < c` garde alors `c_T`, la plus lente) ([stockage à relaxation thermique](02-pipe.md#stockage-à-relaxation-thermique)) ; le plancher baisse alors de `c_T/c_s`, soit d'environ 20 % pour le méthane à 70 bar, et le contrôle d'équilibre initial l'évalue déjà avec les origines du premier pas. Sans transport convectif, les caractéristiques du modèle sont `±c`. La comparaison est faite avant la résolution et sur l'état candidat. La limite scalaire correspond au coefficient amont `(C − 1/2)/(C + 1/2)` du schéma boîte à vitesse gelée, avec `C = Λ Δt / Δx`. Pour le système non linéaire, ce contrôle de maillage s'applique dans le domaine subsonique. [Fokken et al., §3.2](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0) · [Kolb, Lang et Bales, analyse scalaire](https://link.springer.com/article/10.1007/s11075-009-9287-y) · [Essais du réseau transitoire](../../../back/crates/gazflow-core/tests/transient_network.rs)

### Précision proche de l’arrondi

Deux précautions numériques utilisent le même seuil de travail
`64 ε`, où `ε = 2⁻⁵²` est l’espacement juste au-dessus de 1 en double
précision. Ce seuil réserve le travail supplémentaire aux demandes situées
à six puissances de deux au plus de cet espacement. Il ne borne pas
l’erreur du réseau. Les échelles, les équations et les critères de
convergence restent les mêmes. Les réglages par défaut désactivent
les deux précautions.

| Opération | Condition |
|---|---|
| Dernière correction sans organe actif conservé | `relative_tolerance ≤ 64 ε` |
| Dernière correction avec organe actif conservé | `continuity_tolerance ≤ 64 ε` |
| Sommation compensée des échanges, dans les deux cas | `relative_tolerance ≤ 64 ε` ou `continuity_tolerance ≤ 64 ε` |

1. Quand la direction complète de [Newton](../../../back/crates/gazflow-core/src/steady/newton.rs)
   vient de confirmer la convergence en forme minimum d’un étage implicite
   hors pseudo-temps, le solveur peut encore essayer cette direction une
   fois. Les retours avant calcul d’une direction restent inchangés.
   Le budget d’itérations doit le permettre. La pression garde
   sa marge au plancher. La norme maximale entre le pas proposé et le pas
   effectivement représenté doit satisfaire la tolérance. Si l’état change,
   un assemblage complet supplémentaire vérifie les résidus et la Jacobienne,
   sans nouvelle factorisation pour cet essai. Le carré de la norme du
   résidu initial doit être un nombre normal strictement positif. Celui du
   candidat doit être fini et au plus égal à `(1 − 2 × 10⁻⁴)` fois le
   précédent. En présence d’organes actifs, le solveur recalcule les ancrages
   de pression du candidat et exige leur égalité exacte. Il relit aussi les
   deux états avec le calcul des modes de publication, y compris les débits
   reconstruits des liens contractés. Les modes, les équations de station
   et les listes de contraintes actives de station doivent rester identiques.
   Une erreur de lecture ou un écart, même sur une frontière de coïncidence,
   fait refuser la correction. Si toutes les vérifications passent, le
   rapport compte une itération et décrit le nouvel état. Sinon, le
   solveur conserve l’état déjà convergé et son rapport. Les contrôles
   usuels de rang, de Courant et de partage restent applicables ensuite.
2. Pour le [bilan de masse](../../../back/crates/gazflow-core/src/transient/study.rs),
   la somme compensée de Neumaier garde les termes de faible amplitude
   lorsque les entrées et les prélèvements se compensent. Elle porte sur
   les injections nodales et le combustible compté négativement. Pour
   TR-BDF2, elle sert aussi à sommer les débits de port signés du départ
   et les trois termes pondérés du pas. Le coût est linéaire en nombre
   de termes avec deux accumulateurs scalaires. La variation de stock
   est toujours calculée séparément à partir des densités. Les cumuls
   additionnent à chaque pas la masse nette ainsi obtenue et le défaut
   signé, en double précision, y compris après une reprise.

Le [bilan sur 278 conduites](../validation/planning/bilan52/README.md)
isole le cas où seule la tolérance de continuité demande ce traitement.
La révision `be49148` ne compensait les échanges que sur le critère
relatif. Les valeurs des cumuls antérieurs restent celles de la sauvegarde.
Les bilans des nouveaux pas et les empreintes des journaux peuvent donc
changer, même à états hydrauliques identiques. Une reprise à l’identique
nécessite le même exécutable. Cette réduction ne rétablit pas les termes
déjà perdus lors de la formation de chaque débit nodal.

La [réplication R08](../validation/transient/replication/README.md)
contrôle l’effet des arrondis cohérents de nombreuses conduites. Les
[tests du réseau](../../../back/crates/gazflow-core/tests/transient_network.rs)
vérifient également le bilan TR-BDF2 d’une rampe de soutirage avec frottement
et dénivelé aux tolérances relatives de 10⁻⁸ et 10⁻¹⁴.

### Distinguer une erreur de somme et un résidu qui se répète

Sur le [maintien prévisionnel de GasLib-582](../validation/planning/replan49/README.md),
le bilan externe est contrôlé à partir des injections et du combustible.
Un [second calcul](../validation/planning/replan49/diagnostic.py) décompose
le défaut de la journée en deux termes. Pour chaque conduite, il prend la
variation de masse entre les deux extrémités de l’intervalle et retranche
l’intégrale des débits nets à ses ports. Aux nœuds, il compare cette
intégrale aux échanges externes nets. Les densités et les débits de la
trajectoire sont relus en arithmétique décimale à 75 chiffres.

Sur la variante C, refaire la somme des défauts de J2 en décimal change
le résultat d’environ 5 × 10⁻²³ kg. En revanche, la contribution cumulée
de la seule conduite `pipe_1` vaut 8,93 × 10⁻⁸ kg. Les 36 derniers pas
laissent les densités inchangées. Un très faible écart de débit entre
les deux extrémités suffit alors à faire croître le défaut dans le temps.

La [variante expérimentale E](../validation/planning/replan49/newton.patch)
essaie sur une copie du solveur la direction finale déjà disponible avec
les organes actifs et les tolérances de C. Elle exige les mêmes contrôles
de convergence et de décroissance du résidu que le premier procédé
ci-dessus. Les modes sont ensuite comparés pas à pas. Dans le
[moteur généralisé](../validation/planning/newton50/README.md), la tolérance
de continuité sélectionne ce travail sur les réseaux actifs, car le défaut
observé porte sur le bilan local. Cela permet de demander cette précision
sans imposer la même tolérance aux autres résidus. Une baisse du mérite
global ne garantit pas une baisse du défaut de masse cumulé.

## TR-BDF2 et diagnostic de continuité

Pour un pas de durée `h`, TR-BDF2 évalue les frontières aux dates
`t`, `t + γh` et `t + h`. Les [coefficients du noyau](../../../back/crates/gazflow-core/src/transient/integrator.rs)
sont `γ = 2 − √2`, `d = γ/2` et `w = 1/(2√2)`. Les deux étages
implicites utilisent le même coefficient `dh`. Pour le stock `M` d’une
maille et le flux net entrant `Q = ṁ₁ − ṁ₂`, la forme discrète est

```text
M_γ   − M_n = d h (Q_n + Q_γ)
M_fin − M_γ = β (M_n − M_γ) + d h Q_fin
β = −(1 − γ)² / [γ (2 − γ)]
M_fin − M_n = h [w (Q_n + Q_γ) + d Q_fin]
```

Le [calcul de l’historique](../../../back/crates/gazflow-core/src/transient/pipe.rs)
forme la correction BDF par différence des valeurs au départ et à l’étage
intermédiaire, multipliée par `INITIAL_BDF_WEIGHT = β`. Le premier étage
emploie le flux initial et le taux initial de quantité de mouvement.
La masse de frontière et le défaut sont cumulés à chaque état accepté.
Le rapport donne aussi le défaut maximal de continuité en kg/s et son
rapport aux variations de stock et aux flux.
[ADR de l’intégrateur et identité du bilan](../../architecture/adr/l6-tr-bdf2.md)

Le [contrôle massique du service C11](../validation/planning/c11-service.md)
utilise les mêmes poids pour chaque sortie. En notant `q` le soutirage
positif en kg/s et `h` le pas accepté en secondes, la masse livrée vaut
`h q_fin` avec Euler et `h [(q_début + q_γ)/(2√2) + (1 − 1/√2) q_fin]`
avec TR-BDF2. Au début du pas, la somme des débits des conduites arrivant
au client moins celle des départs utilise les profils acceptés dans leur
orientation de stockage. Une station en dérivation vérifiée apporte aussi
son débit signé sans stockage ni combustible. Le signe est positif à
l’arrivée, négatif au départ. Le rapport hydraulique doit fournir le même
débit aux deux ports et confirmer avec l’état le mode de dérivation
et son équation de pression. Au départ, le moteur relit la solution
stationnaire seulement si l’équilibre et ses modes ont été vérifiés
et si la mesure est demandée. Pour un pas ultérieur, il emprunte le rapport
de l’état accepté. La seconde moitié d’un essai adaptatif utilise celui
de la première moitié. Un rejet ne laisse aucun rapport mémorisé.
En présence d’un port sans historique attribuable,
la livraison TR-BDF2 reste inconnue à cette sortie. Les masses sont
additionnées en kg par client et créneau sur les seuls pas retenus,
y compris les deux demi-pas du contrôle adaptatif si retenus ensemble.
Ce relevé est désactivé dans les études transitoires ordinaires.

Sur l’équation scalaire à vitesse gelée, le plancher
`Δt_étage > Δx/(2Λ)` assure un coefficient amont positif pour Euler
implicite. Ce critère local ne démontre pas la monotonie du système
non linéaire complet. Pour TR-BDF2, le premier étage trapézoïdal n'est
pas monotone et la solution peut dépasser le niveau de Joukowsky derrière
un front raide, au-dessus du plancher. Le test
`tr_bdf2_closure_front_overshoot_is_measured_and_bounded` caractérise ce
comportement sans l'exclure. Il ferme instantanément l'extrémité aval d'une
conduite de 1 000 m qui débite 2 kg/s (sans frottement, EOS idéale) et relève
la variation totale de `p` le long de la conduite avant le retour de
l'onde, rapportée au saut de Joukowsky exact `ρ c Δv`. À la paroi, le dernier saut mesuré
s’écarte de moins de 1 % de cette référence. Le dépassement maximal de `p` au-dessus du plateau et la
variation totale, selon le nombre de Courant `c Δt/Δx` du pas complet, figurent ci-dessous.

| Maillage | Courant | Euler, variation / saut | TR-BDF2, dépassement | TR-BDF2, variation / saut |
|---|---|---|---|---|
| 120 mailles | 1,77 | 1,0000 | 14 % | 1,40 |
| 60 mailles | 2,4 | 1,0000 | 15 % | 1,48 |
| 60 mailles | 3,0 | 1,0000 | 15 % | 1,51 |

Le test Euler `implicit_euler_closure_front_has_no_cell_to_cell_overshoot`
exige une variation totale d'au plus 1,001 fois le saut, soit la valeur
monotone au résidu de Newton près. Un rejeu linéaire indépendant a donné un
dépassement persistant de 16 à 21 % et une variation totale de 1,46 à 1,78
fois le saut pour des nombres de Courant de 1,8 à 3. Les valeurs du
réseau ci-dessus sont dans cet ordre de grandeur, un peu plus faibles. Ce tableau mesure TR-BDF2 seul, au pas imposé, avec un unique pas d'Euler
au saut. L'étude transitoire
(`simulate`) ajoute la reprise lissante décrite dans
[Reprise après discontinuité](#reprise-après-discontinuité). Le seuil de dépassement de 20 % du saut et le rapport de variation totale
de 1,6 encadrent ces trois essais TR-BDF2. Ils ne donnent pas de garantie
sur une autre grille ou une autre vitesse de fermeture.
[Essais acoustiques](../../../back/crates/gazflow-core/tests/transient_acoustics.rs)

La décision de convergence d'une maille vérifie la norme rapportée aux
stocks ainsi que le défaut rapporté aux termes dynamiques après une marge
d'arrondi de huit fois `ε × échelle de stock`. Les deux mesures conservent
la même tolérance de bilan. L'EOS idéale directe évalue la variation
isotherme par `Δp/(Rₛ T)` quand la pression historique est disponible. La
correction de l'historique conserve la valeur de densité effectivement
mémorisée. Les rapports dimensionnels et relatifs bruts restent disponibles.

Un `TransientStepper` réutilise l'analyse symbolique d'un motif CSC identique.
Sur les branches passives, il conserve une factorisation numérique tant que
le rapport des pas reste entre `1/1,5` et `1,5`, les rapports des échelles
entre `1/1,25` et `1,25` et que la norme du résidu décroît au moins de moitié.
Le contrôle applique ces rapports à la dernière factorisation réelle. Une
recherche linéaire en échec déclenche une refactorisation. Les bypass GasLib
explicitement ouverts ont une ligne affine et bénéficient du même réemploi,
avec invalidation si la liste des stations ou le sens commandé change.
Pour les autres organes retenus, le solveur factorise la jacobienne de la
branche courante. Le résultat indique le nombre de factorisations numériques.
Le test de rampe passive en impose moins de douze sur quarante pas.
[Sentinelle de réemploi](../../../back/crates/gazflow-core/tests/transient_network.rs)

### Contraction des bypass GasLib à ouverture forcée

La résolution des étages transitoires inertiels sans convection peut
éliminer les égalités `p_amont = p_aval` et `m_amont = m_aval` des stations
GasLib en bypass forcé. La contraction est réservée aux configurations sans
option de conduite quasi stationnaire et dont les seuls éléments encore
retenus sont des conduites. Les bypass doivent former une forêt après
contraction des raccords sans perte. Aucun groupe fusionné ne peut contenir
deux pressions imposées. Chaque composante doit contenir une pression imposée
ou une conduite avec stock. Si ces conditions échouent, les stations restent
explicites, avec leurs contrôles de rang et de circulation. Le stationnaire
et le contrôle d'équilibre de l'état initial gardent aussi les stations explicites.

La continuité d'un groupe fusionné est la somme des bilans nodaux avant
contraction. Le calcul restitue les débits signés sur l'arbre par les bilans
de ses sous-arbres. Les rapports de station utilisent ces débits pour les
bornes, le sens et l'estampille du mode. Le combustible d'un bypass est nul.

Pour certifier le rang à l'état accepté, on note `(u, v, r, s)` les dérivées
normalisées de la quantité de mouvement d'une maille selon
`(p_amont, p_aval, m_amont, m_aval)`. La continuité linéarisée donne
`δm_aval = δm_amont − a δp_amont − b δp_aval`. On élimine les deux débits avec
ces relations. Les coefficients hors diagonale du bloc de pression sont
`(u + r a)/(r + s)` et `−(v − s b)/(r + s)`, et les sommes de ses colonnes
valent `a` et `b`. Le contrôle impose `r + s < 0`, deux coefficients hors
diagonale strictement négatifs et deux sommes strictement positives, avec
une marge de `64 ε` rapportée à la taille des numérateurs. L'assemblage
identifie les pressions communes et supprime les pressions imposées. Le bloc
global conserve sa dominance diagonale stricte par colonne, donc son rang
plein. Si une maille ne permet pas cette certification, le solveur vérifie
le rang avec une LU fraîche de la jacobienne réduite.

`contracted_station_bypass_matches_the_explicit_transient_equations` compare
les pressions, les débits et le rapport d'un bypass à débit inversé à ceux du
système explicite et vérifie le rejet de deux ancrages.
`forced_open_station_bypasses_preserve_balance_when_contracted` contrôle le
bilan sur quarante pas, le changement de direction et le refus d'une branche
parallèle indéterminée. `sufficient_rank_test_rejects_a_positive_pressure_off_diagonal`
vérifie que le critère refuse un coefficient hors diagonale positif.
[Comparaison des formulations](../../../back/crates/gazflow-core/src/assembly/system/tests.rs) · [Sentinelle réseau](../../../back/crates/gazflow-core/tests/transient_network.rs) · [Critère de rang](../../../back/crates/gazflow-core/src/assembly/system/transient.rs)

## Calendrier et contrôle du pas

Le calendrier donne les états aux ruptures et indique, pour chaque intervalle,
si la consigne précédente est tenue ou si elle rejoint la suivante par une
rampe. Une rampe peut interpoler les pressions et débits imposés, les
consignes d'un régulateur, son ouverture effective ou une consigne de
station de même type. Elle conserve les identifiants, le sens de by-pass
et la configuration des stations. Pour une vanne à état discret, le
calendrier applique l'ouverture ou la fermeture à la fin de la durée de
manœuvre prescrite. Une rampe de coefficient effectif décrit la manœuvre
continue d'une vanne équipée de cette loi.

Le solveur termine à la date de chaque rupture avec la limite à gauche.
Après un saut, il reprend avec un pas d'Euler implicite sans estimation
d'erreur et réinitialise les facteurs. Le pas de reprise vise le pas
précédent divisé par le rapport maximal autorisé. Un changement de mode
détecté entre les états résolus d'un essai déclenche une reprise Euler sur un
intervalle réduit. Un changement est compté lorsque aucun des deux ensembles de
contraintes actives (par organe, y compris les limites actives d'une station)
ne contient l'autre, ou lorsqu'une station change de classe. Le glissement par
la frontière n'est pas compté, le saut direct l'est (fiche
[organes pilotés](10-organes-pilotes.md), section 4.1). Un by-pass qui sort des
bornes de débit de son lien (`OutsideEnvelope` sur l'équation du by-pass) ne
change pas de classe. Sa loi et sa jacobienne sont celles du by-pass des deux
côtés de la borne. L'état sauvegardé
indique les dernières équations des organes et les limites actives des stations
(champ facultatif), ce qui permet cette comparaison dès la première reprise.

Avec `step_doubling`, le [contrôleur](../../../back/crates/gazflow-core/src/transient/step_control/error.rs)
compare un pas entier à deux demi-pas. Il utilise la moyenne des densités
des **deux ports** de chaque maille et, avec inertie, la moyenne de leurs
débits signés. La thermique ajoute les températures de gaz et, le cas échéant,
de paroi et de sol. Les fractions des constituants n’entrent pas directement
dans la norme. Pour chaque composante, `a` est la valeur du pas entier,
`b` celle des deux demi-pas et `atol` son échelle absolue.

```text
E = max |a − b| / [(2^r − 1) (atol + rtol max(|a|, |b|))]
```

L’ordre `r` vaut deux pour TR-BDF2 sans transport retardé et un pour Euler,
la thermique ou le transport d’une composition non uniforme. Si `E > 1`,
le contrôleur rejette les solutions d’essai. Sinon, il retient les deux
demi-pas et additionne leurs bilans. Chaque étage implicite, y compris
celui d’un demi-pas, doit dépasser le plancher inverse de Courant.
Le calcul signale un échec si le pas minimal, le plancher ou une rupture
datée empêchent de réduire le pas en restant admissible.

Après un rejet pour erreur, le pas peut être réduit à nouveau sans borne de
rapport vers le bas, jusqu'au pas minimal de l'étude et au plancher inverse de
Courant, qui restent en vigueur. Le rapport maximal ne limite que le premier essai d'un pas
(`dernier pas accepté / rapport`) et la croissance qui suit. Auparavant, un seul
niveau de réduction était possible, et l'étude s'arrêtait en `IllPosed` à une
erreur supérieure à un alors que le pas pouvait encore diminuer.
Une rupture de pente de pression imposée reste un point d'arrêt du calendrier.
Elle peut libérer le retard acoustique de la rampe. Le contrôleur isotherme
adaptatif prépare le nœud par une décroissance géométrique des pas puis
utilise Euler implicite avec une estimation d'erreur pendant la récupération.
Le défaut de quadrature est la moitié de la différence entre l'incrément
d'Euler et le pas multiplié par la dérivée initiale de chaque maille.
La tangente finale filtre le défaut sur les lignes différentielles de
continuité et de quantité de mouvement. Les lignes algébriques gardent un
second membre nul. Le résultat est normalisé avec les tolérances absolues et
relatives de l'étude. Le pas respecte le plancher d'Euler, et les premiers
essais continuent de respecter la borne du rapport. TR-BDF2 reprend lorsque
le pas proposé fournit la marge de réduction nécessaire au-dessus de son
plancher. [Diagnostic C5 et raffinement](../validation/transient/b02-c5-pressure-slope.md)

Quand TR-BDF2 est adaptatif, sans transport de composition ni de chaleur,
avec un plancher inverse de Courant et un rapport maximal de pas `R > 1`,
le contrôleur garde la date finale `u` de l'essai rejeté pour changement
de mode. À partir du dernier état accepté à `t`, il plafonne la proposition
Euler à `(u − t)/R` avant d'appliquer les bornes usuelles de
rapport, de calendrier et de plancher. Ces bornes peuvent conduire à
atteindre ou dépasser `u`. Chaque résolution redétermine les équations
actives et les événements. Si le régime reste le même, le défaut filtré
d'Euler doit rester inférieur ou égal à un. Ce contrôle ajoute une factorisation.
Sur le pas qui change de régime, le défaut n'est pas défini et la série
conserve une estimation absente. La date mémorisée est abandonnée au
changement effectif, à l'échéance, à un saut, lors d'une nouvelle action
conditionnelle ou d'une modification de la fermeture logique de station.
Si le changement ne se reproduit pas, `u` reste fixe et le minimum
strictement positif du pas interrompt la décroissance géométrique.
La reprise se termine dès que `t ≥ u`. Une impossibilité de satisfaire
les bornes ou d'avancer en virgule flottante reste une erreur.
La date `u` sert à proposer les pas et ne certifie aucun franchissement physique.
Voir le [rejeu C4 et C5](../validation/transient/b13/README.md#reprise-des-bascules-le-27-décembre-2026).

Après une bascule confirmée par le pas Euler de reprise, le premier
essai adaptatif suit TR-BDF2, avec sa borne de rapport. Si cet essai échoue au
contrôle local, il compte dans les rejets. Le nouvel essai peut démarrer au
minimum admissible d'Euler, avec le même défaut filtré. Le pas imposé et le
traitement des sauts déclarés gardent leur fonctionnement.
[Diagnostic C4](../validation/transient/b03-c4-station-restart.md)
Si l'arrondi du temps de fin consomme la marge d'un découpage, le
contrôleur avance la coupure d'un flottant lorsque les deux pas
respectent encore le plancher et le rapport imposé.
Seul le dernier étage de l'état publié construit le résultat complet
(diagnostics de mailles, avertissements, débits normaux). Les autres
étages et les essais exécutent les mêmes calculs susceptibles d'échouer,
dans le même ordre, et ne remplissent que les champs dont le contrôle du
pas, les bilans et les vérifications ont besoin. Avec suivi de parcelles,
tous les étages gardent le résultat complet. Le résultat publié est
inchangé au bit près (test `transient_reference`).
[Sentinelles réseau](../../../back/crates/gazflow-core/tests/transient_network.rs)

### Reprise après discontinuité

À un saut déclaré du calendrier, le contrôleur réinitialise les facteurs
et vise un premier pas d’Euler implicite égal au pas précédent divisé par
le rapport maximal. Après ce seul pas, TR-BDF2 dépassait encore le plateau
de 15 à 20 % sur les essais ci-dessous. Le contrôleur prolonge donc la
reprise tant qu’au moins une conduite présente un front raide.

Pour une conduite d’au moins 21 mailles, `N` est le nombre de points,
`Δᵢ = pᵢ(t) − pᵢ(avant la rupture)` et `p̄` la moyenne des pressions
actuelles. La fonction `front_is_steep` exige simultanément

```text
V = Σ |Δᵢ₊₁ − Δᵢ| > 10⁻⁵ p̄
max |Δᵢ₊₁ − Δᵢ| > max(0,05, 3/(N−1)) V
```

Le terme `3/(N−1)` évite de considérer comme raide une variation lisse
sur une conduite peu maillée. Le compteur `TransientSeries::restart_euler_steps`
recense les pas de reprise acceptés. Chaque reprise est limitée à 64 pas.
Les pas d’Euler qui lissent un saut déclaré restent sans estimation locale.
Ils croissent au plus selon le rapport maximal et le plafond demandés,
sous réserve du calendrier et du plancher de Courant. Une bascule interne
de mode seule ne déclenche pas ce suivi du front.

Les [essais de reprise](../../../back/crates/gazflow-core/tests/transient_restart.rs)
suivent la fermeture instantanée jusqu’à 97 % du temps de transit.
Le tableau compare les résultats avant et après prolongement de la reprise,
avec 4 à 23 pas d’Euler dans les essais concernés.

| Cas | Dépassement | Variation / saut | Pas acceptés |
|---|---|---|---|
| pas imposé, 120 mailles, 68 pas / transit | 17,8 % → < 0,01 % | 1,52 → 1,0001 | 77 → 77 |
| pas imposé, 60 mailles, 25 pas | 20,0 % → 0,02 % | 1,67 → 1,0004 | 35 → 35 |
| pas imposé, 60 mailles, 20 pas | 20,5 % → 0,22 % | 1,72 → 1,0049 | 30 → 30 |
| doublement, 120 mailles, pas max. transit/20 | 17,5 % → 1,8 % | 1,66 → 1,047 | 30 → 30 |
| doublement, 60 mailles, pas max. transit/10 | 14,7 % → 0,5 % | 1,49 → 1,013 | 20 → 20 |

Ces essais avec doublement emploient une tolérance relative de 10 pour
observer l’effet du plancher sur un front non résolu. Pendant la reprise,
l’intégration est du premier ordre en temps et diffuse le front sur environ
20 mailles. Le saut à la paroi est conservé dans ce cas. Le test de rampe
`transient_reference` reste inchangé à l’octet près.

### Mode d'exploitation à pas imposé

Avec `step_control.adaptive = false`, le transitoire vise le pas maximal.
Hors reprises et essais supplémentaires, un pas d’Euler implicite coûte
une résolution d’étage et un pas TR-BDF2 en coûte deux. Le champ
`normalized_error` reste absent. Les ruptures du calendrier peuvent
raccourcir le pas. Si Newton échoue, y compris pendant une reprise Euler,
le contrôleur divise le pas par deux dans les limites du pas minimal et
du plancher inverse de Courant. Il augmente ensuite le pas selon le rapport
maximal jusqu’au pas demandé. Les réductions sont comptées dans
`rejected_steps` et consignées dans `step_reductions` avec `time_s`,
`failed_seconds` et `retried_seconds`. Un échec au pas minimal arrête l’étude.
Le mode imposé laisse l’erreur de discrétisation à contrôler par raffinement.

Sur le réseau maillé de `transient_reference` (rampe de demande,
1 200 s, maille de 1 km), avec un pas imposé de 40 s contre le doublement
(tolérance relative 0,01, pas de 1 à 40 s), l'écart en norme max aux sept
instants communs vaut 55,85 Pa sur les pressions nodales (1,1 × 10⁻⁵ de
l'ancrage à 5 MPa) et 0,04798 kg/s sur les débits aux points de
conduite. Le test `imposed_step_stays_within_the_measured_gap_of_the_adaptive_reference`
fixe 56 Pa et 0,048 kg/s comme bornes. Le test
`a_newton_failure_halves_the_imposed_step_then_returns_to_it` limite Newton à
huit itérations pour provoquer des échecs et vérifie la réduction puis le retour.

### Événements conditionnels (étape 4B)

Un événement lit une grandeur calculée à la fin de chaque pas accepté, pression d'un nœud (Pa) ou débit à l'entrée d'un élément (kg/s, positif de `from` vers `to`), relue dans `TransientState`. Il porte un seuil, un sens (`above` ou `below`), un seuil de réarmement optionnel du côté sûr du seuil (hystérésis), une tolérance en temps `time_tolerance_s`, un délai optionnel `delay_s` et une action. Les actions sont les commandes programmées existantes (`open`, `close`, `regulate`, et la commande de station, y compris l'arrêt). Leur effet est celui de `Event::apply` de l'API v2.

**Armement.** La condition de déclenchement est stricte. Une valeur égale au seuil ne déclenche pas. Au premier état, l'événement est armé si cette condition est fausse. Il se désarme après un déclenchement. À la fin d'un pas accepté, il se réarme en atteignant ou en dépassant le seuil de réarmement du côté sûr. L'égalité suffit pour le réarmement. Une observation manquante laisse l'événement désarmé jusqu'au retour constaté du côté sûr. En l'absence de seuil distinct, le seuil de déclenchement sert aussi au réarmement.

**Localisation.** Quand l'extrémité résolue d'un essai se trouve du côté déclenché pour un événement armé, le contrôleur cherche un intervalle plus court par subdivision, jusqu'à la tolérance en temps. Les essais de subdivision contribuent au compteur d'étages. Ils gardent le décompte distinct des rejets d'intégration. Le déclenchement et la valeur restent ceux du premier état accepté du côté déclenché. Aucun état interpolé ne commande un organe.

Chaque réduction d’essai doit donner une date de fin représentable
strictement entre le départ et la fin de l’essai courant. Le contrôleur
ajuste la subdivision au calendrier avec la même réserve que lors de la
tentative suivante, puis tient compte de l’arrondi de la date. Après un
saut, la durée disponible doit permettre la reprise Euler et, s’il reste
du temps, le retour à l’intégrateur de l’étude. Sans subdivision admissible,
la localisation signale sa limite. En cas d’échec de Newton, le moteur
renvoie l’échec sur l’intervalle. Le [cas de reprise B04](../validation/transient/b04-conditional-events.md#reprise-après-un-saut)
vérifie que la même subdivision ne se répète plus.

Le contrôleur examine aussi l'étage intermédiaire de TR-BDF2 et, lorsqu'il accepte les deux demi-pas, leur point de raccord et leurs étages intermédiaires. Si les extrémités d'un pas restent du côté sûr alors qu'un étage indique un franchissement possible, il essaye de placer une extrémité plus tôt. Un témoin d'étage seul n'exécute aucune action.

**Ordre des actions.** Les événements constatés sur le même état lisent tous cet état avant la première action. Les déclenchements sont listés par instant puis par ordre de déclaration à instant égal. L'action prend effet à l'instant de déclenchement plus le délai. À instant d'action égal, le calendrier programmé est appliqué d'abord, puis les actions conditionnelles dans l'ordre de leur déclaration, y compris si leurs délais diffèrent. Si plusieurs actions écrivent la commande du même organe, la dernière de cet ordre l'emporte. L'échantillon de l'instant d'action porte la limite à gauche. Un changement effectif de commande suit la reprise des discontinuités. Une action à la fin de l'horizon ou après celui-ci reste publiée sans modifier le calcul.

**Intervalles non résolus.** Le pas reste au-dessus du minimum de l'étude et du plancher inverse de Courant de la méthode. Si un franchissement entre extrémités ne peut pas être encadré dans la tolérance, le moteur publie l'événement avec `tolerance_met: false`, applique la commande à partir du constat accepté et signale l'intervalle `time_tolerance`. Si un témoin intérieur subsiste sur un pas que le contrôleur ne peut plus écourter, l'intervalle est `interior_witness` et aucune action n'est appliquée pour ce seul témoin. Une valeur d'extrémité absente donne la raison `missing_observation`. Chacune de ces raisons rend `conditional_monitoring.status` égal à `unresolved`. Le statut `sampled` indique l'absence d'intervalle signalé sur les observations disponibles. Un franchissement entièrement entre les états examinés peut passer inaperçu. Aucun statut n'établit le respect continu des limites.

**Modes.** Les [essais B04](../validation/transient/b04-conditional-events.md)
prennent le pas imposé comme référence. En adaptatif, le test
`the_adaptive_controller_brackets_the_crossing_too` encadre le
franchissement avec une action sans effet. Une manœuvre qui modifie
le débit peut encore conduire à un arrêt `IllPosed` si l’erreur locale
excède la tolérance au plancher. [Limites](../limitations.md)

Les [essais du contrôleur](../../../back/crates/gazflow-core/tests/transient_events.rs)
rejouent une journée de 24 h à trois manœuvres, aux pas imposés de 300
et 150 s. Ils exigent un seul déclenchement dans un intervalle d’au plus
10 s et un écart d’au plus 10 s entre les deux dates de déclenchement.
Le débit de la vanne fermée doit s’annuler. Les seuils de bilan sont
de `1e-12` de la masse stockée par pas et `1e-11` en cumulé. D’autres cas
couvrent une rampe à franchissement connu, l’hystérésis, le délai,
les seuils sur débit, les commandes simultanées, une excursion intérieure
et une observation initiale absente.

### Journée complète sur GasLib-582 (lot 2C)

L’[essai de 24 h](../../../back/crates/gazflow-io/tests/transient_day_582.rs)
utilise le scénario synthétique à faible débit du banc D14. Chaque sortie
soutire 0,02 kg/s avant modulation et une seconde entrée injecte 0,02 kg/s
de méthane pur. L’ancre de pression absorbe le bilan. Le [profil horaire](../../../back/crates/gazflow-io/tests/support/day_profile.rs)
module les soutirages suivant `1 + 0,1·sin(2πt/86 400)` avec interpolation
linéaire. TR-BDF2 utilise un pas imposé de 300 s, des mailles d’au plus
2 km et des sorties détaillées aux heures rondes.

Le relevé du 6 décembre 2026 compte 896 cellules, 313 pas acceptés dont
24 détaillés, 18 rejets et aucune réduction consignée. Le défaut de masse
cumulé vaut `4,65e-8 kg` pour une tolérance de `1e-7 kg`. Le maximum par
pas, `1,28e-8 kg`, est publié à titre descriptif. Le seuil de `1e-8 kg`
des petits réseaux reste propre à ces derniers. Cette journée se distingue
du [témoin en charge de 12 h](../validation/benchmarks/temoin-582/README.md)
et de la nomination publiée `nomination_mild_618` dont l’initialisation
échouait dans la campagne historique.

### Résultats à la demande

Avec `TransientConfig::retain_outputs_only`, la série ne garde que les échantillons de la grille et le dernier (qui porte les bilans cumulés). `TransientSeries::accepted_steps` compte tous les pas. Par défaut, tous les pas sont gardés.

`TransientConfig::output_times_s` fixe la grille de sortie (des ruptures du
calendrier, que l'API v2 ajoute déjà pour `output_times_s`). Hors de la grille et de
l'instant final, le dernier étage de chaque pas ne construit pas le résultat
détaillé (`TimedSample::detailed` faux). L'état, le chaînage des bilans cumulés
et la suite des pas restent identiques, et les échantillons de la grille sont
identiques au bit près à ceux d'un calcul sans la demande (test
`results_at_the_output_instants_do_not_depend_on_computing_on_demand`). Le suivi
de parcelles et le transport thermique conservent le résultat complet à chaque étage.

L’[API v2](../../architecture/api-v2.md#transitoire-http-et-websocket) publie par défaut chaque pas accepté via l’observateur, sans conserver l’historique des états internes. Avec `output_mode: requested`, elle active les résultats à la demande en hydraulique seule. En thermique ou en qualité, elle filtre les sorties après le calcul de chaque pas. À calendrier et réglages identiques, la sélection conserve les valeurs publiées aux instants communs. Ajouter de nouveaux instants peut modifier le découpage des pas et l’interpolation des profils. Une comparaison des deux modes conserve donc `output_times_s` et fait varier uniquement `output_mode`. Le [test sur 24 h](../validation/README.md#sorties-transitoires-à-la-demande) mesure séparément le nombre de pas acceptés et le volume de l’archive.

La mémoire consacrée aux sorties dépend du nombre de résultats publiés et de la taille du réseau. Le serveur conserve ces résultats jusqu’à l’archivage et garde aussi les trames du flux en cours pour les connexions tardives. Réduire les sorties ne limite pas la croissance des parcelles de transport.

Pour un état initial fourni, la série rapporte les résidus de la boîte
en annulant les dérivées temporelles. Elle mesure également les écarts
entre pressions de connexion et pressions mémorisées, et entre les
masses volumiques mémorisées et celles de l'EOS. Une histoire physique
hors équilibre peut servir de condition initiale, avec son diagnostic. Au départ d’un stationnaire, le [contrôle des machines](../validation/transient/b14/equilibre-initial.md) réévalue leurs inconnues locales en SI avec les commandes de l’instant zéro.

### Estimateur embarqué (option `error_estimator: "embedded"`)

Pour TR-BDF2 sans reprise ni rejet, le doublement de pas coûte six
étages implicites par pas accepté. L'option
`solver_options.step_control.error_estimator = "embedded"` le remplace par
l'estimateur embarqué de TR-BDF2 (Hosea et Shampine, *Appl. Numer. Math.* 20,
1996 et Bank et al., 1985), qui n'en coûte que deux. Le mode par défaut reste
`step_doubling` (valeur omise de l'estampille).

La formulation du dépôt (étage trapézoïdal de poids `d·h`, puis BDF2 de poids
`d·h` avec `INITIAL_BDF_WEIGHT`) équivaut à `y_{n+γ} = y_n + d·z₁ + d·z₂` et
`y_{n+1} = y_n + w·z₁ + w·z₂ + d·z₃`, avec `γ = 2 − √2`, `d = γ/2`,
`w = √2/4` et `z_i = h·f(Y_i)` dans la formulation différentielle. Le test `derivative_history_does_not_need_the_previous_derivative` vérifie que `z₃` reconstitué
égale `h·f(y_{n+1})` sur un problème linéaire. Les poids d'ordre trois
`b̂ = ((1−w)/3, (3w+1)/3, d/3)` vérifient `Σb̂ = 1`, `Σb̂c = 1/2`,
`Σb̂c² = 1/3` et `b̂ᵀAc = 1/6` pour `c = (0, γ, 1)`. Les lignes de la
matrice des étages `A` sont `(0, 0, 0)`, `(d, d, 0)` et `(w, w, d)`.
Ici `Ac = c²/2` composante par composante. Le test
`embedded_weights_satisfy_the_order_conditions` vérifie les quatre égalités. L'estimation
`(b − b̂)·z = ((4w−1)/3)·z₁ − z₂/3 + (2d/3)·z₃` estime l’erreur locale
de `y_{n+1}` sans garantie de majoration.

Dans le système algébro-différentiel, le contrôleur reconstitue les
incréments à partir des états d’étage,
`z₂ = (y_{n+γ} − y_n)/d − z₁` et `z₃ = (y_{n+1} − y_n − w·z₁ − w·z₂)/d`.
Ce dernier ne dépend pas de `z₁` (`z₃ = (y_{n+1} − y_n − (w/d)(y_{n+γ} − y_n))/d`),
ce qui donne la propriété FSAL sans dériver le système. Le terme `z₁` du pas suivant
est le `z₃` du pas précédent, multiplié par le rapport des pas (les `z` valent
`h·f`). L'estimation ne porte que sur les composantes différentielles de la
norme du doublement de pas (masses volumiques moyennes de maille et débits
moyens des mailles à inertie), avec les mêmes tolérances absolues, la
tolérance relative s'appliquant à `|y_{n+1}|`. Au premier pas, après Euler, une reprise,
un changement de mode ou un échec de Newton, `z₁` manque. Le contrôleur retombe sur le doublement de pas, dont le dernier demi-pas
fournit le `z₃` du suivant. Le transport de parcelles à composition non
uniforme ou thermique (couplage retardé, ordre un) garde le doublement de pas.
Avant tout redémarrage Euler, un rejet de l'embarqué conserve le `z₃`
de l'état de départ pour le nouvel essai. Après au moins un redémarrage
Euler dans la simulation, un refus par la paire embarquée déclenche
une vérification indépendante au même pas. La dérivée et les facteurs
sont réinitialisés. Le doublement recalcule le pas entier et les deux
demi-pas avec les mêmes tolérances. Seule la solution des deux demi-pas
peut être acceptée. Si elle échoue aussi, le pas doit diminuer ou le
calcul s'arrête au plancher. Un refus par doublement ne peut pas
déclencher la même vérification en boucle.

Le noyau compte chaque refus dans `rejected_steps` et les vérifications
dans `embedded_rechecks`. Le critère de redémarrage porte sur l'historique
de la simulation en cours. Son effet peut donc durer au-delà du premier
front. Les [essais de fermeture](ruptures57.md) mesurent le dépassement,
la variation et le nombre de pas, indépendamment de la norme locale.

L'ordre pour `resize_factor` reste deux, soit l'exposant `−1/3`. L'estimation
est un `O(h³)` (erreur locale de la solution d'ordre deux), comme l'écart
du doublement de pas divisé par `2² − 1`. Le test d'ordre
(`embedded_estimate_follows_the_true_local_error`, `y' = −y + sin t`) donne un
rapport estimation/erreur vraie entre 0,7 et 1,5 pour `h` de 0,4 à 0,05 et
une division par 6 à 10 à chaque demi-pas.

Avec l’embarqué, le contrôleur publie le pas entier. Le doublement conserve
la solution des deux demi-pas sans extrapolation. En régime asymptotique
d’ordre deux, l’erreur locale du pas entier peut atteindre environ quatre
fois celle des deux demi-pas sur le même intervalle. Le facteur de réduction
théorique du pas est alors proche de `4^(1/3) ≈ 1,6` à tolérance égale.
L’estimation embarquée reste brute, sans le filtre de raideur de Hosea
et Shampine, et peut surestimer l’erreur des modes raides.

#### Contrôle analytique sur une décroissance raide

Sur `y′ = λy` avec `y₀ = 1` et `z = hλ`, l’étage intermédiaire vaut
`(1 + dz)/(1 − dz)`. En le reportant dans les deux combinaisons de poids,
on obtient la valeur avancée `R` et l’estimation signée brute `E`.

* `R(z) = [1 + (1 − 2d)z] / (1 − dz)²`
* `E(z) = (3√2 − 4)z³ / [6(1 − dz)²]`

Au voisinage de zéro, `R(z) − exp(z)` et `E(z)` ont le même terme
dominant d’ordre trois. Quand `z` tend vers moins l’infini sur l’axe
réel, l’erreur vraie tend vers zéro tandis que `E(z) ∼ √2 z / 3`.
À `z = −100`, l’erreur vaut environ −0,04406 et l’estimation −44,08.
Le test `raw_embedded_estimate_overstates_the_error_of_a_stiff_decay`
compare l’algorithme aux expressions rationnelles à quatre valeurs de `z`.

Cette limite de l’estimateur est étudiée par [Hosea et Shampine, 1996](https://www.sciencedirect.com/science/article/pii/0168927495001158).
Le cas scalaire ne permet ni d’attribuer un rejet sur réseau à un mode
précis, ni de conclure à l’ordre trois sur l’ensemble des variables
algébriques.

Le [banc B13](../validation/transient/b13/README.md) montre la limite pratique
de ce choix. Sur le tube à 200 mailles, le doublement intègre 120 s et
respecte les seuils de comparaison au pas fin. L’embarqué s’arrête à 30 s
lors du changement de pente du soutirage. Les deux estimateurs terminent
la journée calme du 135. Ces résultats justifient de distinguer le choix
de l’estimateur des comparaisons de coût à méthode identique.

#### Essais antérieurs de filtrage et de réutilisation

L'essai de décembre 2026 est un prototype qui a été retiré. Son code n'est pas dans le dépôt et les chiffres qui suivent (41 pas, 11 rejets, 4,413 s, 20 factorisations) ne sont pas reproductibles depuis le dépôt. Il a projeté l'erreur brute des moyennes de
maille dans les lignes dynamiques normalisées de Newton et résolu le
système avec le facteur LU du dernier étage, à durée implicite et
échelles identiques. Les lignes algébriques avaient un second membre
nul. Le filtre a ensuite reprojeté les corrections de pression et de
débit aux ports vers les moyennes de maille, via la dérivée de l'EOS
pour la masse volumique. Il a nécessité une factorisation
supplémentaire lorsque le cache du solveur représentait un autre pas
ou une autre normalisation.

Sur le réseau maillé de `transient_estimator`, le prototype filtré
rejette 5 pas à une tolérance relative de 0,03, contre 0 pour le
doublement. À 0,01, l'embarqué brut atteint une erreur normalisée de
1,112456 au pas minimal de 8,81546 s, à 88,383 s. Le prototype
filtré échoue d'abord au raccord à 1 200 s car la durée restante est
inférieure de 4,62 × 10⁻¹⁴ s au minimum déduit du rapport
de pas, alors que le plancher physique de 8,81546 s est respecté.
La correction d'arrondi permet de respecter les deux bornes et de
terminer sans modifier les empreintes de `transient_reference`.
Avec cette correction, le prototype filtré
totalise 41 pas acceptés et 11 rejets, contre 33 et 4 pour le
doublement. Aux instants communs, le plus grand écart sur les sondes
est de 0,120 fois la tolérance relative demandée.

Sur GasLib-135 (D14, 24 h, pas maximal 300 s, 8 fils Rayon), les
médianes de trois passages sont de 12,217 s pour le doublement
(1 728 étages, 2 factorisations), 3,982 s pour l'embarqué brut
(580 étages, 2 factorisations) et 4,413 s pour le prototype filtré
(580 étages, 20 factorisations). Les trois variantes terminent sans
rejet. Les rejets supplémentaires du prototype sur le réseau maillé,
et des temps qui restent au-dessus de la cible D14 de 2 s, ont conduit
à conserver le doublement de pas par défaut et l'embarqué brut en option.

### Plancher inverse de Courant et réemploi des facteurs

Le plancher inverse de Courant garde la borne du doublement de pas (étage
d'un demi-pas), plus prudente que celle de l'estimateur embarqué. Le
premier pas et les reprises exigent les demi-pas lors du retour au
doublement. Pour une durée minimale d’étage `F`, la borne du pas
TR-BDF2 adaptatif avant marge vaut `2F/d`. Elle reste en vigueur même
si l’historique permet une estimation embarquée sur le pas entier.
À midi sur la [pointe de 10 %](../validation/transient/b13/pointes/README.md),
`F ≈ 2,907896 s` donne 19,856 s avec la marge, au-dessus des 15 s demandées.
Le calcul `F/d ≈ 9,928 s` pour le seul pas entier ne couvrirait pas
le retour au doublement. Cette variante n’a pas été validée.

Le contrôleur utilise le plancher inverse de Courant du dernier état
accepté pour choisir le prochain pas. Il tient compte de la plus
petite durée implicite utilisée par l'estimateur. Au sein de chaque
étape, la borne est aussi réévaluée avant Newton et après convergence.

Lorsque le gaz est homogène avec une table de pression fixe, le
[balayage des mailles](../validation/benchmarks/d14-full-networks/courant.md)
peut réutiliser la dernière évaluation de `ρ` et de `√(1 / (∂ρ/∂p)ₜ)`
à pression absolue identique au bit près. La vitesse et le caractère
subsonique sont vérifiés séparément à chaque extrémité. Le réemploi
ne traverse ni un changement d’état ni une frontière de tâche parallèle.

La borne peut augmenter entre le début et la fin d’un pas.
Le [contrôleur](../../../back/crates/gazflow-core/src/transient/step_control.rs)
applique cinq règles.

1. Il place un pas au plancher avec une marge relative de `10⁻⁶` et une
   marge d’arrondi liée au temps absolu.
2. Si un étage refuse le pas à cause de sa nouvelle borne, il tente une
   fois `pas × (plancher / durée de l’étage reçu)` avec la même marge.
3. Le plancher physique prime sur la limite de croissance au retour d’une
   reprise Euler.
4. Avant une rupture, il réserve la place du pas suivant avec le plancher
   de l’intégrateur de l’étude. Le plancher d’un pas Euler de reprise
   peut être trop faible pour garantir le retour à TR-BDF2.
5. La réserve tient compte du plafond de croissance du pas suivant, `rapport ×
   pas`, qui ne cède qu'au plancher de ce pas suivant. Un reste plus long que
   cette portée mais plus court que deux planchers ne peut être couvert : le
   pas est alors allongé jusqu'à `reste / (1 + rapport)`, pour que le suivant
   atteigne la rupture, ou raccourci pour laisser deux planchers. Avec la
   relaxation thermique (célérité adiabatique), une bissection d'événement
   au plancher Euler de 1,09 s laissait 8,41 s avant la fin, au-delà de
   `max(4 × 1,09 ; 7,45)` s, et l'étude s'arrêtait. Le pas est désormais de
   1,9 s (`a_restart_bisection_leaves_a_tail_that_the_next_tr_step_reaches`).
   Pour un rapport d'au moins deux et une réserve égale au plancher du pas,
   la règle ne s'applique jamais.

Les tests `a_step_set_on_the_floor_clears_a_floor_that_grew_by_8e_9`
et `a_refusal_on_the_candidate_state_redoes_the_step_above_the_candidate_floor`
contrôlent la marge et la reprise sur une borne augmentée.

Les essais au pas entier et au demi-pas conservent leurs facteurs
séparément. Chaque série reste ainsi dans le voisinage du pas qui a
déterminé sa factorisation, y compris au rapport deux du doublement
de pas. Un changement de mode ou de topologie invalide les deux
caches.

Lorsqu'un facteur compatible est disponible et que l'assemblage
ne conserve aucun organe actif, Newton
calcule la direction avec le seul résidu. Après un pas accepté par
la recherche linéaire, il réutilise le résidu de cet essai. Il
assemble la jacobienne courante dès que le facteur ne suffit plus,
pour vérifier la convergence et pour établir les diagnostics de
rang. Les lois actives conservent l'assemblage différentié à chaque
itération.

Avant les campagnes avec table préparée sur D14 GasLib-135, un passage instrumenté du doublement de pas a
compté 4 943 assemblages différentiés (4,643 s), 3 215 recherches
linéaires (2,107 s), 3 456 résolutions triangulaires (0,589 s) et
2 factorisations (0,007 s). Après réutilisation du résidu, la
médiane de trois passages est passée de 12,217 à 11,492 s
(environ 6 %), avec 1 728 étages et la même trajectoire bit à bit.
Sur un pas de test avec un facteur disponible, le solveur
n'assemble qu'une jacobienne et ne refactorise pas.

Les [premières mesures de 24 h sur les trois réseaux GasLib](../validation/transient/l6-gaslib-performance.md) donnent les paramètres de l’estimateur, les temps, la dérive de masse et le nombre de factorisations.

### Maillage transitoire par défaut de l'API

Quand la requête ne fournit pas `max_cell_length_m`,
[l’étude transitoire](../../../back/crates/gazflow-study/src/transient.rs)
déduit une longueur maximale avant le calcul de l’état initial. La valeur
explicite de l’appelant reste prioritaire. La primitive `PipeMesh::new`
garde une maille par conduite sans limite. L’étude appelle
[`default_max_cell_length_m`](../../../back/crates/gazflow-core/src/transient/mesh.rs)
avec les pressions imposées de base et, pour un état fourni, ses pressions
nodales. Le calcul de célérité utilise directement l’EOS, la température
et la composition de référence de la configuration hydraulique.

La règle `Δx = 2·c·f·Δt` vise un plancher `Δx/(2Λ)/f` inférieur au pas maximal. `f` est la plus petite fraction implicite d'un étage (1 pour Euler, 0,293 pour TR-BDF2, divisée par deux en mode adaptatif). `Δt` vaut la moitié du pas maximal, ce qui laisse de la marge au rapport maximal de pas et aux pas raccourcis par les ruptures. `c` est la plus petite célérité de la loi de stockage aux pressions déclarées pour l'état initial, multipliée par 0,8 : la célérité isotherme `√(dp/dρ)_T` avec `pipe_storage: isothermal`, sinon, et par défaut, la célérité adiabatique `c_s` à ces pressions et à la température de référence (`default_max_cell_length_m_for_storage`) : la maille par défaut s'allonge dans le rapport `c_s/c_T`, 1,26 pour le méthane à 70 bar, et le plancher reste sous le pas maximal. Cette marge vise à couvrir la variation de gaz réel et le terme convectif `c − |v|` pour des vitesses de conduite usuelles. Pour une célérité minimale avant marge de 380 m/s, `c = 304 m/s`.
Au pas maximal de 300 s en mode adaptatif, la cible vaut 45,6 km pour Euler
et environ 13,36 km pour TR-BDF2.

La longueur maximale par défaut est relevée si nécessaire à `L_max/1000`, où `L_max` est la longueur de la plus longue conduite. Ce choix limite le découpage à 1 000 mailles par conduite et l'étude peut alors échouer explicitement (« cannot fit a step ») plutôt que de construire un système démesuré. Les conduites plus courtes que `Δx` gardent une seule maille. La longueur retenue et son origine (`declared` ou `default`) sont publiées dans le champ `mesh` de la réponse, et la longueur entre dans l'empreinte des frontières de l'estampille. Un profil de conduite fourni avec l'état initial doit donc couvrir les points du maillage ainsi déduit.
