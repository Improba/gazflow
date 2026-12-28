# Limites du modèle GazFlow v2

Les résultats qualifient le réseau, les commandes et les conditions du calcul. L’estampille identifie l’EOS, les options du modèle et du solveur, le réseau et les frontières. Les champs publiés comme solutions respectent les contrôles du solveur. Les résultats d’un autre modèle ou d’une autre version doivent être rapprochés avec leurs hypothèses. [Conventions](model/00-conventions.md) · [Matrice de validation](validation/README.md)

[Dossier scientifique](README.md) · [Matrice de validation](validation/README.md) · [Registre des usages](../plans/plan-implementation-simone.md#registre-des-23-usages)

## Domaine des lots 61 à 66

La [matrice](validation/README.md#lots-61-à-66) distingue la validation
analytique, l'accord entre discrétisations, le rejeu identique et les
données de laboratoire. Sur GasLib-4197, les huit sondes ne couvrent pas
les extrema entre pas. L'intervalle entre deux relevés communs atteint
une heure. Les journées à départ partagé n'évaluent pas l'erreur des
300 premières secondes. Leur contrôle à 500 m porte uniquement sur
ces cinq minutes. La pression conservée dans une zone sans stockage est
une condition initiale à documenter. Une pression admissible commune aux
cinq grilles permet de comparer les calculs, sans déterminer la pression
de terrain.

Le choix automatique des conduites et le réglage de la pression finale
ont été vérifiés séparément. La reprise du pilote sur 1590 conserve
des classes uniformes, une commande réglable et une grille de recherche
de 75 s. Les conditions de reprise et les preuves de durée sont propres
à ce banc. Les nouvelles commandes des lanceurs de validation ne sont
pas des paramètres de l'API HTTP. Ces résultats ne démontrent pas
l'équivalence industrielle avec SIMONE.

## Domaine des calculs du 27 décembre

Sur [GasLib-4197](validation/transient/c05/stock58/README.md), les quatre
consignes finales ont été réglées séparément sur les journées utilisées
pour les mesurer. Les durées inférieures à cinq minutes concernent le rejeu
à pas maximal de 300 s sur le poste mesuré. Les résultats ne garantissent
ni le délai sur une autre machine, ni la restitution à un pas différent,
ni la disponibilité de la pression supplémentaire sur une source réelle.
À [commandes fixes](validation/transient/c05/convergence58/README.md), les
deux critères de pression passent sur les quatre séries. L'écart maximal
de la 1590 en relaxation passe seulement de 21,841 à 20,731 Pa sur les
deux dernières comparaisons. L'ordre de convergence et les pressions
entre observations restent à établir.

Sur la [nouvelle série 1590](validation/transient/c05/fenetre59/README.md),
changer la largeur des classes de composition modifie davantage certaines
pressions que diviser le pas par deux. À largeur 0,001, le maximum entre
75 et 37,5 s est de 3,561 Pa, mais le seul passage de 0,001 à 0,0001 à
75 s donne 10,656 Pa. La validation doit donc couvrir ces deux réglages.
Les coûts et capacités des parcelles restent propres aux cas étudiés.
Les résultats antérieurs au [correctif des masses molaires](model/sensibilite59.md)
gardent la version du moteur utilisée pour les calculer.
Le [raffinement de 120 conduites](validation/transient/c05/pilotage60/README.md)
réduit l'écart maximal aux classes fines à 1,940 Pa sur les deux grilles.
Le secteur retenu dépend des débits de départ et des sorties déjà étudiées.
Il n'existe pas de borne d'erreur garantie pour d'autres programmes.

Sur [C4](validation/transient/b13/README.md#reprise-des-bascules-le-27-décembre-2026),
respecter le budget de quatre rejets ne garantit pas la date de bascule.
L'intervalle de constat atteint 150 s et le retard observé 60,84 s. Des
comparaisons limitées aux seules dates adaptatives peuvent masquer un pic.

Le [réglage multisource](model/pilotage59.md) est une recherche locale.
Sa réussite dépend des capacités déclarées et de la prévision. Le mode
`stock` exige aussi un rejeu sur des pas plus fins. Les contrôles portent
sur les pas acceptés et n'excluent pas un dépassement entre deux pas.
La [restitution automatique sur GasLib-4197](validation/transient/c05/pilotage60/README.md)
porte sur la 1590 en relaxation, en supposant disponible une hausse de
1 027,876 Pa de la dernière consigne. Elle emprunte un adaptateur de
rejeux externes du pilote. Le chargement de ce banc complet avec son
amorce spécifique dans la commande `stock` reste hors de cet essai.

Le [sol multicouche](model/radial58.md) est couplé au transport dans le
noyau Rust. Les mesures de Leeds portent sur un banc à eau. Les bilans du
réseau et la comparaison en conduite fermée ne remplacent pas des données
thermiques de gazoduc. L'[ordre deux](model/radial59.md) est mesuré
à forçage fixé. Les [départs en écoulement](model/demarrage59.md)
passent après remaillage avec un coût élevé sur le démarrage brutal.
Les échecs à 100 et 10 m restent reproductibles.
Le [suivi en flux et l'amortissement](model/demarrage60.md) réduisent
le coût sur 20 s à maillage identique. Le gain sur les mailles plus
grossières n'est pas établi. Le suivi en flux ne borne pas la
mémoire des parcelles et du journal d'événements.

La [sélection automatique de Newton](model/newton60.md) est le choix
par défaut des nouveaux calculs transitoires. L'anticipation est limitée
à certaines études hydrauliques à gaz fixe avec table isotherme.
Le banc 4197 avec transport du gaz garde le chemin de référence.

## Ce que couvraient les essais du 26 décembre

Le changement de consigne à zéro est traité au niveau du [calendrier de l'étude](model/ruptures57.md).
La primitive TR-BDF2 seule utilise l'état fourni. Une étude dont le premier profil
remplace la consigne de base peut donc changer d'empreinte après recalcul.
L'option embarquée peut désormais [vérifier un pas rejeté après reprise](model/07-numerics.md#estimateur-embarqué-option-error_estimator-embedded)
par deux demi-pas, ce qui change la trajectoire ou le coût d'une étude
auparavant interrompue. Sur C4, deux combinaisons dépassaient alors le
[budget de quatre rejets](validation/transient/b13/README.md#contrôle-des-bascules-le-26-décembre-2026).
Dans un secteur isolé, l'incertitude sur l'instant de fermeture peut persister
dans les pressions jusqu'à la fin de la journée.
Sur [GasLib-4197](validation/transient/c05/relaxation57/README.md), les
seize journées du moteur corrigé respectent le bilan à 10⁻⁷ kg. À commandes
inchangées, aucune ne restitue le stock à moins de 1 kg. Le maximum sur
tous les nœuds ne décroît strictement que sur une des quatre séries.
Les pressions horaires ne bornent pas les pointes entre observations.

Le [sol multicouche](model/radial57.md) et le [raffinement local](model/adaptation57.md)
étaient accessibles dans la bibliothèque Rust. Le premier était alors testé
isolément. Le second recalcule chaque départ permanent, sans transférer un
historique de lots entre grilles. Aucune validation sur gazoduc instrumenté
n'est apportée par le banc de Leeds. Les [marges de pression](validation/planning/fiabilite57/README.md)
sont des sensibilités aux scénarios testés. Des extrema peuvent se produire entre
deux pas. Le [chronométrage de Newton](model/newton57.md) ne qualifie aucun délai en exploitation.

## Que prouve un rejeu identique ?

La concordance du régime stationnaire ne vérifie ni la loi de stockage
ni le couplage de composition du transitoire. Pour les
[dossiers antérieurs](../contracts/study-v1/README.md#lecture-des-versions-antérieures),
une option absente peut désigner une autre méthode que le défaut actuel.

La [comparaison sur 4 197 nœuds](validation/transient/c05/stabilite46/README.md)
porte sur les champs exportés à 325 fins de pas, avec les mêmes commandes,
conditions et limites modifiées. L’égalité des sorties hors chronométrage
et mémoire ne mesure ni l’erreur par rapport à une conduite réelle, ni les
extrema entre les pas. Les 38 plafonds de pression et le minimum de débit
d’origine restent incompatibles avec ce scénario. Un bilan de masse
satisfaisant ne rend donc pas cette conduite du réseau admissible.

## Portée des comparaisons publiques

Sur le [triangle](validation/transient/osiadacz_triangle/simone.md), les
courbes sont numérisées et les paramètres de gaz partiellement connus.
Pour [TransHyDE](validation/transhyde/README.md), la pression est estimée
sur chaque conduite retenue avec débit imposé et résistance étalonnée.
La comparaison du stock réutilise un scénario de référence et les deux
états terminaux. Le volume supposé invariant entre 2030 et 2045 est mis
en défaut sur une conduite. Aucun essai ne valide la prédiction autonome
du réseau complet. Les [lois de détente de l’azote](validation/transient/e06/detente/gaz_reel.md)
sont évaluées séparément. Sur [onze autres capteurs](validation/transient/e06/detente/trajet/README.md),
le calcul prévoit quatre baisses qui n’apparaissent pas dans la fenêtre
de mesure. Sur ce même essai, le [témoin en gaz parfait avec frottement](validation/transient/e06/detente/paroi/README.md)
améliore les délais des fortes baisses et dégrade ceux des faibles baisses.
Sur le [banc en gaz réel](validation/transient/e06/detente/paroi_reelle/README.md),
le frottement améliore le délai moyen pour HEOS mais la baisse prévue de
15 bar à PT213 manque dans les observations à 5,13 MPa.
Avec [échanges thermiques et paroi d’acier](validation/transient/e06/detente/thermique40/README.md),
ce faux passage disparaît sur le même essai. Les 42 délais ont une erreur
absolue moyenne de 0,352 ms. Cette comparaison sur un tube avant réflexion
ne valide ni la [bifurcation en gaz parfait](validation/transient/e06/rupture40/README.md)
ni l’ouverture d’une conduite réelle. Le régime sonique reste hors domaine pour le moteur de réseau.

Le [raffinement de l’inversion GERG](validation/cases/gerg-nist-grid/README.md)
réduit les erreurs moyennes sur la grille de contrôle, avec encore trois
inversions de pente sur 200 écarts entre voisins numériques. La précision
des mesures de terrain ne se déduit pas de cette comparaison. Sur le
[582 avec compression](validation/nominations/c12-day582/README.md), les
deux bilans passent après correction. Les commandes et la contribution de
la source de référence restent celles de l’étude.

Consulter les [repères scientifiques et industriels](validation/benchmarks/reperes-publics.md).
Le [rapprochement avec GasTranSim](validation/transient/yamal/README.md)
concerne une conduite idéale avec état initial connu. Le [réseau de 582 nœuds](validation/benchmarks/temoin-582/README.md)
emploie des commandes synthétiques et des stations génériques. La
[restitution horaire sur 135 nœuds](validation/transient/b13/README.md)
ne borne pas une pointe entre deux sorties. Ces trois expériences ne
qualifient ni un réseau d’exploitation ni une vitesse relative à SIMONE.

Sur la [pointe de 10 %](validation/transient/b13/pointes/raffinement.md),
réduire le pas de temps ne suffit pas à stabiliser le niveau de stock
entre deux maillages. Le plus grand écart horaire entre mailles maximales
de 2 km et de 1 km reste voisin de 17,52 kg à 75 et 37,5 s. Le seuil
temporel de 10 kg s’applique à maillage identique. Un bilan de masse
satisfaisant sur chaque calcul ne garantit pas la précision du stock.

Sur le [banc de 4 224 nœuds](validation/transient/replication/README.md),
les 48 cas respectent les seuils après correction à très haute précision.
Les six refus antérieurs sont documentés. Les 2 112 paires indépendantes de ce banc diffèrent
du [réseau GasLib-4197](validation/transient/c05/README.md), où des
dépassements de pression subsistent après 24 h.

## Domaine physique

Le [contrôle sur le méthane humide](validation/hydrates-e08/rosee42/README.md)
montre que substituer la rosée du prototype à la rosée fournie peut inverser
le diagnostic de condensation. Sur les [détentes d’azote](validation/transient/e06/detente/experience42/README.md),
le choix de paroi qui améliore les temps de passage en pression laisse un
écart moyen de 14 K sur la température de gaz avec une sonde supposée
instantanée. Conserver les domaines et les refus actuels.

Le [calcul de cuve](model/blowdown-e06.md) est une étude autonome.
Les trois hypothèses thermiques supposent une température uniforme dans la
cuve. La section effective est une entrée. Les [essais sur air](validation/transient/e06/cuve/README.md)
ne valident ni la rupture d’une conduite ni les changements de phase.
Le débit de tuyère peut être sonique sans étendre le domaine du réseau.

L’[échange fini](validation/transient/e06/cuve/echange53/README.md) impose une
conductance constante et une paroi maintenue à la température initiale du
gaz. Son inertie et la stratification du gaz sont ignorées. Aucune valeur
de conductance n’est déduite des essais. Un passage de pression peut
survenir plus tard que dans les deux cas de référence.

Le volet [Décharge de cuve](validation/transient/e06/cuve/etude/README.md)
suppose une ouverture instantanée, une contre-pression constante et un gaz
parfait de propriétés fixes. Un écart de temps entre les deux hypothèses
ne borne pas l’erreur d’une installation réelle. Les [réflexions sur air](validation/transient/e06/retours47/README.md)
laissent des désaccords de période et de phase. Pour la [cuve reliée à une conduite](validation/transient/regulation47/README.md),
le premier contrôle sans retard s’arrête à 16 s. Le [contrôle à 24 s](validation/transient/regulation49/README.md)
montre que certains cas encore servis à 16 s atteignent ensuite le minimum
de stock. Les retards de mesure et de commande ont des effets distincts.

Le [banc d’azote en tube droit](validation/transient/e06/tube49/README.md)
autorise une coupure instantanée de pleine section sur un tube idéal seul.
Le front réfléchi est calculé jusqu’à son premier retour à la coupure.
Aucune branche, ouverture progressive, friction ou chaleur de paroi n’est
prise en compte par cette commande. La [comparaison aux 16 pressions](validation/transient/e06/tube49/mesures/README.md)
laisse un écart maximal de 15,43 bar. Ce domaine distinct ne modifie aucun
des refus du moteur de réseau. L’[essai de paroi en acier](validation/transient/e06/tube49/paroi/README.md)
réduit l’erreur moyenne sur les points après réflexion. Son biais de
+0,42 bar sur ces 189 points et la surreprésentation du capteur au fond
empêchent de généraliser ce résultat. Le navigateur lit quatre séries
du banc quand les entrées correspondent exactement à cet essai.

Le [tracé d’exercice](validation/transient/e06/README.md#préparer-le-tracé-dun-exercice)
repère une section géométrique sur la révision du formulaire. Aucune
simulation d’accident n’est créée. Le diamètre relatif n’est ni une
fraction du débit ni un coefficient d’ouverture de vanne.

Le [traitement des capteurs en désaccord](model/d02-fenetre-conflit.md)
est une option de l’estimateur de conduite. Il n’agit pas sur les données
publiques déjà notées ni sur l’estimation des réseaux maillés.

- **Fermeture sur une conduite isolée** emploie les [volumes finis caractéristiques](model/02-pipe.md#volumes-finis-caractéristiques-sur-une-conduite-isolée).
  On suppose le gaz idéal isotherme, le débit initial nul, une géométrie
  horizontale uniforme, une seule fermeture sans réouverture et une paroi
  aval imperméable. Le seuil est surveillé aux instants calculés.
  Une excursion entre deux instants peut passer inaperçue. L’action intervient
  après la mesure. L’export concerne ce calcul autonome. Le réseau TR-BDF2
  conserve son échec de précision sur la première grille du témoin R03.

- La [comparaison de renforcements](validation/nominations/c08/README.md) concerne des réseaux passifs avec une entrée et une sortie, sur des horizons stationnaires distincts. La coupe capacitaire donne une borne supérieure. Un point vérifié donne une borne inférieure. Un échec du solveur ne prouve pas l’impossibilité de servir la demande.
- Le [réservoir idéal](model/11-reservoir.md) est une étude indépendante. La pression dépend du stock à température et volume fixes. Le calcul ne transmet pas les contraintes au solveur réseau.
- Le volet **Autonomie d’un réservoir** porte sur le premier contact avec une limite dans l’horizon saisi. Le contact avec une capacité peut précéder un déficit. L’intervalle affiché reflète la résolution de restitution. Le dossier local permet de relancer le même calcul autonome avec ses paramètres. [Critères et limites du banc](validation/transient/b07-reservoir.md)

- Les conduites représentent un écoulement de gaz monophasique en une dimension, dans le régime subsonique visé par les essais. Les équations d’Euler en une dimension représentent l’inertie et la propagation de pression. La qualification porte sur les conduites intactes et les lois d’ouvrages disponibles. Les ruptures, les chocs compressibles et les changements de phase sortent de ce domaine. [Lois et maillage](model/02-pipe.md)
- Par défaut (`pipe_storage: thermal_relaxation`), l’écart de température du gaz suit l’isentrope et relaxe vers une paroi tenue à la température de référence, avec un temps d’échange calculé (convection forcée de Chilton-Colburn, convection libre de McAdams, conduction) : la célérité est adiabatique pour une manœuvre rapide et isotherme pour une variation lente. Pour le méthane GERG à 288,15 K, la célérité adiabatique dépasse l’isotherme de 20 % à 40 bar, 26 % à 70 bar et 32 % à 100 bar ; sur une fermeture brusque à 70 bar, le saut vaut ρc_sΔv à 0,1 % près, et une rampe de plusieurs heures reste à 0,03 % de l’isotherme. Limites : capacité thermique de la paroi d’acier non représentée hors du modèle radial de la thermique couplée (entre la minute et l’heure, le gaz réel garde de l’ordre du tiers de son écart, que le modèle efface), corrélations d’échange à ±30 % environ (sensibilité publiée), advection de l’écart négligée. La corrélation de convection libre du gaz au repos (McAdams) n’est connue qu’à un facteur deux près : sur une journée d’un grand réseau, l’écart de température résiduel qu’elle gouverne déplace le stock de fin de journée de 1,2 t sur 33 400 t par rapport au stockage isotherme ; la sensibilité de ce chiffre à la corrélation n’a pas été mesurée. Avec la thermique couplée, l’étage hydraulique suit la même relaxation avec l’échange du modèle thermique de l’étude, coefficient global `U` vers le sol (`τ = ρc_pD/(4U)`, adiabatique pour `U = 0`) ou film radial vers la paroi, à partir de la température des lots ; en coefficient global, le gaz garde ainsi la chaleur de compression des heures (`τ ≈ 2,6 h` pour un DN500 à 70 bar et `U ≈ 2 W/(m²·K)`), sans paroi à capacité. `pipe_storage: isothermal` demandé avec `thermal` garde l’ancien comportement, décalé d’un pas. Les résultats transitoires publiés avant ce changement ont été calculés en stockage isotherme, et les études thermiques publiées avant le 25 décembre 2026 aussi ; les fiches C03, C04, couplage56, B02, B03, B04, matin55 et estime56 ont été recalculées le 25 décembre 2026, les autres portent une note datée ([état des fiches](validation/README.md#choisir-une-vérification)). Un dossier d’étude antérieur, dont la requête omet la loi, est rejoué en stockage isotherme, comme son estampille l’indique. [Stockage à relaxation thermique](model/02-pipe.md#stockage-à-relaxation-thermique) · [Thermique couplée](model/02-pipe.md#thermique-couplée)
- Le maillage par défaut du transitoire (45,6 km en Euler, 13,4 km en TR-BDF2 avec les réglages par défaut et une célérité de 380 m/s avant marge ; avec la relaxation par défaut, la célérité retenue est l’adiabatique et les mailles s’allongent dans le rapport `c_s/c_T`) vient du plancher de CFL inverse et non d’un critère de précision spatiale. Pour suivre un front, fixer `max_cell_length_m`. Le stock d’une maille est un trapèze sur la masse volumique : il sous-estime le stock du profil permanent de 0,2 % pour une maille de 70 à 60 bar et de 0,9 % de 70 à 50 bar.
- La mémoire radiale du sol est une seule capacité en couronne. Par rapport à une diffusion radiale fine, le flux au sol après un échelon vaut 0,19 fois la référence à 1 h, 0,71 à 1 jour, 1,22 à 7 jours et 1,31 à 30 jours.
- En N-1 à commandes fixes, une machine en panne met sa station à l’arrêt sans by-pass, et la panne d’une station retire aussi son by-pass. Un verdict de sortie isolée peut donc venir de cette convention et non du réseau.
- La thermique est formulée à faible Mach, avec échanges à coefficient global ou [mémoire radiale de paroi et de sol](model/05b-transient-thermal-coupling.md#paroi-sol-et-conditionnement-facultatifs) sur les conduites configurées. Elle couvre le transport de l’enthalpie, le travail de pression transitoire et la détente isenthalpique aux organes concernés. Les [contacts gaz-paroi simultanés](validation/transient/paroi53/README.md) gardent une température commune par lot et un cₚ gelé par échange. Le calcul demande un pas plus court si 1 024 subdivisions ne suffisent pas. La couronne homogène à deux capacités garde un champ lointain imposé. Les hydrates et la conduction axiale sont hors du modèle. La qualité suppose le mélange parfait aux nœuds et néglige la diffusion axiale. La [réduction facultative de lots](validation/transient/c02-quality-memory/README.md) conserve les quantités intégrées mais peut lisser les fronts à l’intérieur des classes. Une limite de capacité peut interrompre le calcul. Le transitoire utilise des frontières en pression ou en débit massique. [Thermique](model/05-thermal.md) · [Qualité et énergie](model/06-quality-energy.md)
- Le [suivi des livraisons](validation/transient/c04-delivery/README.md) attribue au stock initial une origine distincte. Le mélange est instantané aux nœuds. Les durées de dépassement sont limitées par les sous-intervalles de transport et la résolution des lots. Les volumes, PCS et indices de Wobbe dépendent des bases déclarées. Aucune certification de comptage n’a été réalisée.
- Pour les propriétés du gaz, les cas GERG de référence couvrent un domaine de températures, de pressions et de compositions documenté. Les tables utilisent les recettes sources déclarées, avec les règles de prolongement des axes physiques et de refus de composition hors simplexe. Les valeurs calorifiques volumiques dépendent des références ISO 6976 explicites et du domaine d’application de la méthode. [Propriétés et interpolation](model/01-gas.md) · [ISO 6976](model/calorific-iso6976.md)
- Viscosité : Lee-Gonzalez-Eakin (sans H₂) et Lennard-Jones (avec H₂) diffèrent de −6,2 % pour le méthane à 70 bar et 288,15 K, de −7,5 % à 1 bar. Entre 0 et 1 % d'H₂, une pondération linéaire assure la continuité ; c'est une convention numérique sans mesure à l'appui dans cette plage. La loi Lennard-Jones n'est validée qu'entre 10,7 et 247,5 bar (15 points). Son terme dilué porte le facteur 0,95 attribué à l'équation 27 d'Owuna et al. (2025), dont le texte n'a pas pu être relu (accès refusé) : le code n'a pas été modifié. À basse pression, ce terme domine : la loi donne 8,39 µPa·s pour H₂ pur à 298,15 K et 1 bar (8,83 sans le facteur, +5,3 %) et 10,17 µPa·s pour le méthane à 288,15 K et 1 bar, 7,5 % sous LGE (10,99). Un biais de l'ordre de −5 % est donc possible en distribution basse pression, hors du domaine mesuré. Les paramètres de He, O₂, CO, H₂O, H₂S (Svehla, 1962) et de n-C₇ à n-C₁₀ (relations de Chung et al., 1988) ne servent qu'aux traces et ne sont validés par aucune mesure de mélange. [Viscosité](model/01-gas.md#transport-et-bases-calorifiques)
- GERG-2008 : une racine plus dense que le point pseudo-critique de Kay, sous sa température, est refusée (`LiquidLikeRoot`). Ce garde-fou n'est pas un calcul d'enveloppe : au-dessus de la température pseudo-critique, un état diphasique ou rétrograde d'un gaz riche peut encore être publié comme homogène. La plage étendue (60–700 K, ≤ 70 MPa, hors 90–450 K et ≤ 35 MPa) est acceptée ; `Gerg2008::range` la distingue, mais aucun avertissement n'est encore publié dans le résultat détaillé, faute de liaison avec l'assemblage des avertissements. [GERG](model/01-gas.md#composition-et-choix-deos)
- Papay et AGA linéaire : aucune borne n'est appliquée. Steinbach (2015) les annonce pour le gaz naturel jusqu'à 150 et 70 bar (`PseudoCriticalForm::max_pressure_pa`), sans borne de température réduite. Pour H₂ pur à 70 bar et 283,15 K, Papay donne Z = 1,000001 contre 1,0430 pour GERG : masse volumique et stock surestimés d'environ 4 %, sans avertissement dans le résultat. [Corrélations réduites](model/01-gas.md#composition-et-choix-deos)
- La température de refoulement des machines suit le premier principe avec l'enthalpie de l'EOS (h₂ = h₁ + H/η) ; la hauteur reste la forme isentropique fermée à κ d'aspiration, à −0,07 à −0,19 % de la hauteur exacte GERG entre 30 et 85 bar, d'où un écart de 0,005 à 0,08 K sur T₂. La perte terminale dynamique du port de refoulement est évaluée à la température d'aspiration : elle est sous-estimée d'environ 10 % à 50 → 70 bar. Les pertes fixes ne sont pas concernées. [Température de refoulement](model/04-stations.md#température-de-refoulement)
- La vanne Cv suit la CEI 60534-2-1 avec l'exposant isentropique κ = ρc²/p du gaz réel en place du rapport cp/cv. Le domaine CEI 1,08 < κ < 1,65 est contrôlé ; la norme ne traite pas le gaz réel, ce choix est celui d'ISO 5167-1 et ISO 9300. [Vanne Cv](model/03-cv.md)
- Les [stations libres et génériques](model/04-station-control.md#niveaux-de-modélisation) donnent des puissances de préétude. Elles ne modélisent ni le combustible ni le coût des entraînements. La vérification NoVa exige une commande détaillée pour comprimer.
- Les machines utilisent des cartes et des lois fournies pour des états établis. Le pompage et l’étouffement bornent le domaine. Le modèle ne représente ni le démarrage mécanique, ni la réponse des contrôleurs, ni les transitoires de recyclage. En stationnaire et en transitoire, une station sous consigne d’aspiration, de débit ou de vitesse est fermée à débit nul lorsque son refoulement serait inférieur à l’aspiration (en transitoire, décision hors Newton entre essais, date connue au pas près, au plus deux changements d’ensemble par pas). Si cette fermeture isole une zone en demande, le diagnostic nomme la zone privée de référence de pression. Certaines conventions du catalogue GasLib-582 restent ouvertes : le piston en fonctionnement réduit et son couple maximal indiqué à zéro, et la configuration mixte de la station 5 (un piston et un turbo-compresseur sur deux arbres dans le même étage), dont la répartition garde un degré de liberté que seule une vitesse imposée sur l’un des arbres lève. [Commandes de station](model/04-station-control.md) · [Piston GasLib](model/piston-gaslib.md)

## Réflexions sur des branches

Sur les [essais pneumatiques](validation/transient/e06/ondes45/README.md),
le calcul isotherme sans frottement restitue mal la décroissance des
oscillations après plusieurs retours. Les petits écarts de pression autour
de l’ambiante, les diamètres égaux et les fonds fermés ne reproduisent pas
la décharge à deux lèvres du cas de rupture. Le refus reste nécessaire.

Le [banc d’air à vingt branches](validation/transient/e06/branches50/README.md)
compare les instants de passage d’un seul seuil sur les graphiques publiés.
Les temps d’ouverture et les historiques complets aux tés manquent. La
sensibilité à la paroi ne permet pas de choisir un coefficient d’échange.
Le [second coefficient de contraction](validation/transient/e06/branches51/README.md)
inverse le sens de l’erreur à faible ouverture sans expliquer le front incident.
Avec la [convection dépendant du débit](validation/transient/e06/branches53/README.md)
et une paroi fixe à 288 K, les 24 passages arrivent trop tard. Huit
écarts de grille dépassent aussi le critère de 0,05 s.

Le [test CH₄ et CO₂](validation/hydrates-e08/melanges50/README.md) porte
sur l’équilibre de dissociation, avec comparaison à des pressions de gaz
purs. Il ne valide ni une loi de formation ni une cinétique en conduite.

## Résoudre un régime ne suffit pas à valider le service

Sur les [trois nominations du 4197](validation/transient/c05/nomination50/README.md),
les 39 modifications de bornes restent en vigueur. Les pressions horaires
et les fins de pas n’encadrent pas tous les extrema entre deux pas. Le
[calcul de mélange à une entrée](validation/transient/c05/melange50/README.md)
s’applique en stationnaire à une boucle sans apport interne. Un débit
inférieur à la précision du bilan global peut suffire à déterminer une
solution mathématique. La composition physique d’un volume stagnant reste
inconnue.

## Lecture des relevés de surveillance

Sur [GasLib-582](validation/planning/replan49/README.md), l’amélioration
du stock à minuit avec deux pressions et un débit inclut un changement
d’arrondi. Le [rejeu intégré](validation/planning/replan50/README.md)
contrôle aussi l’effet du pas de temps sur la réalisation simulée. La
prévision et la référence partagent le modèle physique. La demande cumulée
est identique pour les profils continus. Les intégrales numériques de la
demande supplémentaire diffèrent de 2,26 kg entre les deux grilles de
réalisation. Décaler la pointe dans la journée suffit à déclencher des
changements de mode absents de la prévision. La grille diffère. L’ancien
bilan interne du maintien dépassait le seuil. Le [nouveau bilan](validation/planning/bilan52/README.md)
passe de justesse sur les mêmes états. L’écart de grille subsiste. Deux programmes
ne permettent de démontrer ni l’optimalité ni l’observabilité du réseau.

La [sauvegarde GFS2](../testing/reprise49/README.md) s’arrête au repère
de copie. La [reprise des événements suivants](../testing/reprise50/README.md)
dépend du fragment transféré avant la panne, de sa marque de fin et de la
requête complète. [Interrompre le processus](../testing/reprise50/interruption.md)
avant la marque impose de disposer à nouveau du primaire. Le test ne
mesure pas ce que perdrait un site isolé en cours de transfert. La réplication multisite et la livraison à un tiers
restent à éprouver.

La [relève simulée](../testing/surveillance42/README.md) dépend de mesures
synthétiques bornées et du journal local des deux rôles. La vue vérifie
la cohérence du résultat JSON, sans authentifier ses empreintes. L’heure
affichée est celle du scénario. Une alerte désigne un écart de bilan sur
une minute et plusieurs minutes peuvent décrire le même événement. Un biais
qui affecte aussi le volume de contrôle peut imiter une perte. Un incident
pendant une lacune de mesure peut passer inaperçu. Aucun équipement n’est
commandé.

Un [index cumulé indépendant](../testing/surveillance45/README.md) peut
révéler une incohérence entre mesures. Déclarer ce contrôle le rend
obligatoire sur le point concerné. Sur les essais qui ciblent ses pannes,
les douze pertes simulées restent sans alarme. Un index issu du même
signal que le débit ne fournit aucune protection contre leur biais commun.

La [disponibilité des bilans](../testing/surveillance46/README.md) se lit
sur les clôtures reçues après amorçage. Une même interruption peut toucher
les deux tronçons. Son décompte ne mesure ni la durée d’une fuite ni
la disponibilité en temps réel du système de transmission.

Le [signal secondaire](../testing/surveillance47/README.md) décrit un
écart entre les débits locaux et la variation des stocks. Il peut aussi
apparaître sans perte en cas de biais partagé. Le signal ne rétablit pas
le bilan primaire et n’autorise aucune localisation de fuite.
L’absence d’écart sur 910 minutes-tronçons sans perte ne prouve pas un
taux nul. La règle de trois borne ce taux à 0,33 % par minute-tronçon
à 95 %, sous une hypothèse d’indépendance que la persistance ne
respecte pas. Une minute dont le bilan révèle un gain de masse
inexpliqué au-delà de la garde n’est jamais déclarée saine.
Les [prévisions recalées](../testing/prevoir47.md) utilisent des délais simulés
et des données définitives. Les résultats pendant les coupures ne suffisent
pas à choisir une méthode générale.

Le [calcul acoustique avec diffusion radiale](validation/transient/e06/ondes46/README.md)
traite de faibles perturbations dans des tubes d’air rigides au repos. Les
conditions d’ouverture et la réponse des capteurs restent incertaines.
Le refus des ruptures en réseau est maintenu.

## Calcul, données et résultats

Sur la [journée pilotée de 4 197 nœuds](validation/transient/c05/pilotage42/README.md),
les 325 contrôles aux fins de pas passent sous les limites de l’étude. Les
38 plafonds et une borne de débit d’origine restent incompatibles. Le bilan
interne final passe le seuil C05. Le [contrôle des stocks publiés](validation/transient/c05/pilotage42/README.md#stock-publié)
dépassait 10⁻⁷ kg à 77 fins de pas avant la correction des sommes. Avec
la somme compensée, le maximum absolu sur les 325 fins de pas vaut 8,50 × 10⁻⁸ kg. Un tir sur la dernière heure ne prédit
pas exactement l’écart de stock du rejeu continu. Les pas de calcul diffèrent.

- Le [tableau à 24 h](../quickstart.md#vérifier-le-stock-du-lendemain) compare toutes les tranches entières écoulées, sept par page. La tolérance de lecture en kg porte sur la masse aux échéances par rapport à l’ouverture. Elle ne garantit aucune borne entre deux échéances. Il exclut les échéances futures, ne reconstitue aucune sortie manquante et ne corrige pas les changements d’heure. L’écart de pression porte sur les mêmes identifiants publiés aux deux dates. Un stock retrouvé ne prouve ni le retour à l’état initial ni la capacité de livraison ultérieure. Le [pilotage sur sept jours](validation/transient/b13/pointes/campagne/stock/pilotage/README.md) reste isotherme, à composition constante et sans compression active.
- Le [détecteur expérimental à stocks indépendants](../testing/r14-inventaires.md) suppose des mesures qui ne dépendent pas de la prévision indisponible. Sur le banc, il manque trois pertes et produit une fausse alerte. Il n’est pas qualifié pour la surveillance d’exploitation.

- La [table GERG isotherme](validation/transient/b13/pointes/campagne/cli.md) est une approximation à composition fixe. Hors de 1 à 250 bar abs, le noyau prolonge la courbe par sa tangente. L’avertissement de l’interface se fonde sur les extrema disponibles. Il ne couvre pas toutes les évaluations internes du solveur. Garder la formulation directe comme contrôle lorsque l’écart peut changer la décision.

- Le [bilan de pression](model/07-numerics.md#pression-et-stock-en-fin-de-pas) ne couvre que les bornes nodales déclarées et les fins de pas acceptées. Un dépassement pendant le pas, en un point intérieur de conduite ou avant le premier pas peut lui échapper. Pour un calcul interrompu, séparer couverture des observations et durée simulée. La réduction des sorties masque des détails. La relecture d’un résultat local ne les reconstruit pas.

- La saisie guidée du transitoire expose une longueur maximale de maille globale. Le choix du nombre de mailles convertit en mètres sur un réseau à une seule conduite. Une borne de pas ou un pas imposé laisse au moteur la gestion des fins de pas liées aux consignes et aux instants demandés. Le résultat archivé donne la couverture effectivement obtenue. Les paramètres avancés non exposés restent dans le JSON du modèle. [Réglages et unités](../testing/transient-timeline-b09.md#paramétrer-le-modèle-sans-json)

- Le rapport [GasLib-40 sur 49 h](validation/planning/plan49.md#relire-le-rapport-dans-gazflow) couvre deux commandes de la station 4 à demande égale sur le banc isotherme. Le volet contrôle l’empreinte des octets reçus et la cohérence du rapport du lecteur. Les journaux d’origine restent nécessaires pour vérifier les masses à chaque client et les pas acceptés. Le rapport donne le service massique, les stocks et les estimations de combustible. Le coût reste indisponible faute de prix d’achat et de provenance de l’alimentation à pression imposée. L’identité de l’émetteur et la décision d’ingénierie suivent leur propre circuit.

- Dans une comparaison de pressions, le maximum porte sur les instants publiés en commun pour le nœud sélectionné. Lorsque plusieurs instants donnent le même écart absolu, le rapport retient le premier. Aucune interpolation ne complète les lacunes.

- La marge minimale aux sorties de l’étude stationnaire ou du rejeu hydraulique est le plus petit écart signé entre la pression calculée et une borne renseignée sur un nœud de sortie. La borne basse donne la pression moins le minimum. La borne haute donne le maximum moins la pression. Le résumé indique le nombre de sorties couvertes et exige une révision identique. Un écart positif partiel ne vaut ni validation de toutes les sorties, ni respect des seuils contractuels de la nomination, ni approbation.
- Sur le formulaire de capacité, le facteur multiplie les bornes du soutirage nominal. Un facteur de 1 représente le nominal. Chaque fraction vérifiée s’appuie sur un essai et un rejeu hydraulique. Une recherche interrompue, des essais non résolus ou une faisabilité non monotone ne donnent pas un maximum garanti.
- La carte d’un transitoire représente la dernière sortie publiée. Les instants intermédiaires et les extrema entre sorties ne s’en déduisent pas. Une étude de plan et un calcul archivé ont des identifiants distincts.
- Le passage d’une page à l’autre reprend un identifiant de réseau. En particulier, **Simuler une journée** ne transfère ni la commande de la nomination ni son verdict. Un nouvel écran peut lire une révision plus récente du même réseau. Vérifier les consignes, le dossier et la version avant de poursuivre. Le schéma réduit de l’accueil est limité à 50 nœuds et 100 ouvrages. Il indique la connectivité et ne représente ni les débits ni les distances physiques.

- En [mode protégé](../testing/access-and-restore-d06.md), une approbation vise une version archivée. Elle conserve le statut numérique et les limites de l’étude. Le mode batch du navigateur attend le résultat complet et dépend des délais du proxy. Seul un client capable de fournir l’en-tête d’autorisation peut suivre directement le flux WebSocket protégé.

- Les variantes B14 et B14-BIS sur GasLib-11, 40 et 135 emploient des soutirages et des commandes synthétiques. Chaque variante part de son propre état initial. Seuls les octets reconnus pour chacune des deux campagnes sont admis. Cette vérification ne qualifie ni les données ni les résultats. L’indisponibilité s’applique dès le début, sans événement de panne en cours de journée. Une pression de soutien B14-BIS variable suit les consignes horaires du fichier, interpolées linéairement. Le calcul reçoit ces valeurs comme conditions imposées. Les consignes de station et les modes observés font l’objet de contrôles distincts. L’interface montre les données publiées, dont le stock initial lorsqu’il figure dans le résumé. Les calculs terminés exposent le contrôle d’équilibre initial, qui peut manquer après interruption et sur les anciennes archives. Les neuf cas de la première campagne restent refusés. Pour chaque campagne, le rapport du banc porte le verdict d’étude et le contrôle des bornes internes. Les seuils de délai F1 sont des objectifs de recette. [Guide B14](../testing/etude-b14.md) · [Protocole F1](../testing/temps-etude-f1.md)
- Après ouverture d’un résultat archivé ou rejeu d’un ZIP, la variante B14 est retrouvée à partir d’un fichier de campagne reconnu et d’une correspondance unique avec les entrées effectives du dossier. La comparaison porte aussi sur les consignes, le modèle et la grille de publication. Elle est réservée aux rôles Édition et Administration. L’adresse du rejeu restaure le résultat archivé sur le même serveur. Le rapprochement doit être refait avec le fichier de campagne après rechargement. Le verdict physique dépend des résultats du calcul et du rapport du banc. Un ancien dossier dont les entrées explicites ont changé de représentation peut rester sans attribution. [Rejeu B14](../testing/etude-b14.md#comparer-archiver-et-remettre-le-dossier)

- Sur le témoin B14 v1 de GasLib-11, la précision renforcée change la tolérance relative du solveur de 1e-8 à 1e-10. Le fichier d’origine, les autres consignes, le modèle et les seuils du banc servent aussi à cet essai. La convergence, les marges, le bilan et la couverture restent à examiner pour chaque variante. [Guide B14](../testing/etude-b14.md)
- B14-SERVICE couvre trois journées synthétiques de GasLib-11 avec les tolérances du fichier approuvé. La consigne horaire de CS02 à la pointe est interpolée entre les points du fichier. Le suivi se contrôle à partir de la marge de consigne publiée par machine sur les pas acceptés. Un diagnostic de suivi incomplet laisse ce contrôle indéterminé. L’identification d’un rejeu porte sur les entrées archivées, y compris les valeurs de vitesse en tours/s. [Guide B14](../testing/etude-b14.md)

- Dans **Tables CSV**, l’[annexe des minima](../architecture/import-tables.md#transmettre-les-minima-de-pression-revus) peut accompagner les valeurs converties. Son absence laisse les minima absolus utilisables, sans leur interprétation d’origine. Un contrôle d’empreinte ne prouve ni l’identité du déclarant ni la convention retenue par le fournisseur. Les nominations GasLib doivent être conservées à part.
- L’aller-retour CSV préserve les points de mesure des machines et des entraînements. Cette vérification du transfert des données ne qualifie ni l’interpolation, ni les domaines de fonctionnement de ces machines. L’import strict de GasLib-39 refuse six minima ambigus. Le parcours de revue préserve les valeurs d’origine et exige une décision sourcée par ouvrage avant de créer une révision. L’import après revue ne qualifie pas la faisabilité des nominations. [Recette GasLib-39](../testing/corpus/README.md#gaslib-39-diagnostic-des-bornes-à-zéro)

- Les états non convergés et les intégrations interrompues ont un statut explicite. Par défaut, le transitoire arrêté conserve tous les pas acceptés. Avec des sorties à la demande, seuls les résultats demandés et atteints sont consultables. La courbe peut masquer un pic entre deux sorties. Le bilan des nouvelles études indique les extrema globaux observés sur les pas acceptés et leur couverture. Il ne garantit pas la capture du maximum entre deux pas de calcul. L’état initial est compté séparément. Les [minima des stations](model/04-station-control.md#observation-des-stations-en-transitoire) couvrent les contraintes évaluées aux pas acceptés. Une station arrêtée ou en dérivation peut n’avoir aucune contrainte machine évaluée. Les bornes nodales restent contrôlées seulement aux états publiés. Les marges nodales supposent une révision du réseau vérifiée. Elles concernent les bornes de ce réseau. Le ZIP hydraulique ne contient pas les bornes supplémentaires de la nomination. Leur vérification nécessite le témoin séparé de la recette GasLib-11. La comparaison point par point requiert une révision commune et des instants publiés identiques, sans interpolation des écarts. Le rejeu d’un dossier utilise le moteur du serveur destinataire. Ajouter des instants de sortie impose des fins de pas supplémentaires et peut modifier la trajectoire numérique. En thermique et en qualité, la fermeture hydraulique utilise le champ du dernier pas accepté, ce qui ramène l’ordre nominal du couplage à un. Le maillage, la taille du pas et les conditions aux limites affectent l’erreur de discrétisation. [Numérique et performances](model/07-numerics.md)
- Le plancher de monotonie `Δt_étage > Δx/(2Λ)` supprime l’oscillation de maille à maille derrière un front pour Euler implicite seulement. TR-BDF2 peut dépasser le plateau derrière un front raide, au-dessus du plancher : après une fermeture instantanée, le test de caractérisation mesure un dépassement de 14 à 15 % du saut de Joukowsky et une variation totale de `p` de 1,40 à 1,51 fois ce saut (nombres de Courant de 1,8 à 3), contre 1,0000 pour Euler. Un rejeu linéaire indépendant a donné 16 à 21 % et 1,46 à 1,78. Le saut à la paroi reste exact. L'étude transitoire (`simulate`, API v2) enchaîne, après une discontinuité déclarée, des pas d'Euler implicite de taille croissante tant que le front est raide (une maille porte plus de `max(5 %, 3/(N−1))` de la variation de pression, conduites d'au moins 22 points) : le dépassement mesuré tombe de 15 à 20 % à moins de 2 %, sans pas supplémentaire, au prix d'un front étalé sur une vingtaine de mailles ([Reprise après discontinuité](model/07-numerics.md#reprise-après-discontinuité)). La mesure de la puce vaut pour l'intégrateur nu ; les conduites de moins de 22 points ne sont pas lissées. [TR-BDF2](model/07-numerics.md#tr-bdf2-et-diagnostic-de-continuité)
- Le stationnaire et l’initialisation transitoire de l’API emploient le terme convectif si `convective_term = true`. Les mailles explicitement traitées comme quasi stationnaires dans le noyau conservent leur loi algébrique sans convection. Les fermetures thermique et qualité gardent leur domaine de qualification. [Loi de conduite](model/02-pipe.md)
- En l’absence de `max_cell_length_m`, le [maillage par défaut de l’étude](model/07-numerics.md#maillage-transitoire-par-défaut-de-lapi) utilise 80 % de la célérité minimale et la moitié du pas maximal. Le plafond de 1 000 mailles par conduite peut rendre le pas incompatible avec le plancher inverse de Courant. Une longueur explicite trop élevée présente le même risque. Sans limite, la primitive du noyau garde une maille par conduite.
- Le [mode à pas imposé](model/07-numerics.md#mode-dexploitation-à-pas-imposé) ne mesure pas l’erreur temporelle. Hors reprises, Euler implicite utilise un étage et TR-BDF2 deux. Le calendrier peut raccourcir le pas et un échec de Newton provoquer une réduction. Vérifier la convergence par raffinement.
- Le contrôleur adaptatif isotherme reprend les ruptures de pente explicites de la pression imposée par des pas Euler estimés. Les deux bancs C5 et C4 respectent le budget de quatre rejets et les valeurs de palier en stockage isotherme. Avec la relaxation thermique par défaut, C5 le respecte encore et C4 compte huit rejets pour les mêmes paliers. Le contrôle local ne donne pas une borne d'écart cumulée à un maillage plus fin. Il ne date pas la bascule à mieux que l'intervalle de calcul qui la traverse. Les données de ces deux bancs ne qualifient pas les trajectoires thermiques, la qualité du gaz ni les marges des stations réelles. [Contrôle du pas](model/07-numerics.md#calendrier-et-contrôle-du-pas)
- En adaptatif, la reprise après discontinuité reste dépendante des bornes du pas et de la tolérance. Dans le témoin C1 en rampe à tolérance relative `10⁻⁴`, les mailles de 500 m et 400 m sont refusées au départ et celle de 250 m après 3 600 s. Les calculs à 200 m et 125 m atteignent 14 400 s et vérifient les deux paliers. Les manœuvres rapides et les fronts dans les conduites courtes restent sensibles au maillage et à l’intégrateur. [Diagnostic C1 et fronts](validation/transient/b14/regularite.md) · [Contrôle du pas](model/07-numerics.md#calendrier-et-contrôle-du-pas)
- Les événements conditionnels lisent la pression d'un nœud ou le débit à l'entrée d'un élément. Ils utilisent les états acceptés et les étages disponibles pour chercher un franchissement. Le `conditional_monitoring` signale un intervalle lorsque le pas minimal empêche d'atteindre la tolérance ou de confirmer un témoin intérieur. Le statut `sampled` reste limité aux observations. Une excursion entre ces observations peut échapper au calcul, et aucun statut ne certifie le respect des limites en continu. Le réarmement est évalué aux fins de pas. Une action adaptative qui change le débit garde les limites de reprise après manœuvre. [Événements conditionnels](model/07-numerics.md#événements-conditionnels-étape-4b)
- Le rejet d’une configuration pour bilan de zone incompatible ne suffit pas à exclure les autres commandes. Le verdict global reste celui du vérificateur. Dans le [contre-exemple du jour à coefficient 2](../quickstart.md#interpréter-le-verdict), le déficit avant combustible provient de la borne supérieure négative sur l’injection nette totale. Le texte simplifié conserve la justification d’origine dans les détails.
- Le contrôle par point distingue la marge de pression sur la nomination et celle sur le réseau. La synthèse réseau se limite aux sorties dont les bornes et la pression sont connues. Une borne absente ne vaut ni zéro ni une marge infinie. Une marge en bar ne se convertit pas directement en capacité livrable. Le CSV reprend les marges brutes et les tolérances disponibles en Pa.
- L’exécution locale couvre le régime stationnaire, le transitoire par lot et NoVa sur le catalogue installé, hors contexte protégé. Les empreintes vérifient les données du réseau et de la nomination référencée. Elles ne garantissent pas la même version du logiciel, les mêmes bibliothèques ni une concordance bit à bit entre plateformes. La comparaison navigateur et CLI vérifie l’intégration du moteur commun. Une validation physique indépendante nécessite d’autres références.
- NoVa certifie la faisabilité d’un point rejoué avec les conditions déclarées. Une infaisabilité prouvée repose sur la preuve structurelle fournie. Une recherche interrompue, un échec du solveur ou une absence de point vérifié laissent le verdict ouvert. La capacité est encadrée par les points ou preuves obtenus. Le catalogue N-1 dépend des ouvrages et des commandes fournis. [Statuts et relecture](model/08-nova.md)
- Les démonstrations GasLib-11 de l’interface obtiennent un point vérifié pour le jour et la pointe avec G20 et un coefficient des soutirages de 1. Avec le gaz H par défaut, la même recherche de pointe se termine sans point vérifié. Les [hypothèses de calcul](validation/nominations/README.md#démonstrations-gaslib-11-dans-linterface) diffèrent entre l’interface et le banc de recherche `nominated_study`. Le [moteur local](../quickstart.md#calculer-en-ligne-de-commande) exécute la requête du formulaire sur les données installées. Le schéma d’un réseau sans coordonnées complètes indique les connexions et ne permet pas de mesurer des distances. [Parcours de démonstration](../quickstart.md#4-valider-une-nomination)
- Sur les nominations publiées de GasLib-582 (`mild_618`) et de GasLib-135, la recherche se termine sans point vérifié (`not_found`) et aucune infaisabilité n’est prouvée. Sur GasLib-582, chacune des 76 combinaisons de décisions publiées est écartée avec une raison nommée dans le journal. Le choix des décisions discrètes repose sur une énumération filtrée et ordonnée ; aucun étage d’optimisation mixte (MILP) n’est implanté. [Nominations complètes](validation/nominations/README.md)
- NoVa exclut les composantes isolées dont toutes les frontières sont nominées à zéro, vérifie le bilan des autres et rejoue chaque zone en service avec une référence de pression publiée. Le stationnaire direct demande une pression de référence par composante. Le journal de l’étude conserve les décisions évaluées et le premier diagnostic de chacune. [Principes du rejeu](model/08-nova.md)
- En cas d’échec, le diagnostic stationnaire nomme, au dernier itéré, une zone en demande isolée de toute référence de pression ; il décrit l’état du calcul à ce moment. En NoVa, un filtre de bilan par flot écarte avant le solveur des configurations dont le bilan est impossible ; c’est une condition nécessaire, qui ne prouve pas la faisabilité des autres. Un score approché des pressions ordonne ensuite les essais sous budget ; ce n’est pas une relaxation du problème et il n’élimine aucune configuration. Le rejeu complet demeure le seul critère de faisabilité. [Étude de faisabilité 582](validation/diagnostics/gaslib582-nomination-feasibility/README.md) · [Algorithme NoVa](model/08-nova.md)
- Le calage estime les paramètres couverts par les observations et les sensibilités disponibles. Le rang et l’incertitude renseignent sur l’identifiabilité. Le rang numérique ne détecte qu’une déficience exacte. Rugosité et rendement calés sur la même conduite restent presque colinéaires : seul `λ/η²` est bien déterminé. Le calage émet alors un avertissement, de même qu’au-delà d’un conditionnement normalisé de 30. Les intervalles sont linéarisés et tronqués aux bornes déclarées. Le test global du χ² signale des écarts-types déclarés incompatibles avec les résidus, sans remettre la covariance à l’échelle. Les mesures, leurs écarts-types et la paramétrisation doivent être vérifiés avant transfert à une autre topologie ou plage d’exploitation. [Calibration](model/09-calibration.md)
- Un régulateur fermé avec une marge de pression positive, seule alimentation d’une zone sans stockage (ni conduite, seulement des tuyaux courts), ne rend plus singulier le pas transitoire implicite (corrigé en décembre 2026). Sans soutirage, la zone fermée garde sa pression du début de pas, ou la pression d’ouverture d’un organe de frontière si celle-ci l’y oblige (limite à volume nul du bilan de masse). Avec un soutirage, le pas recourt à la continuation pseudo-transitoire et le régulateur rouvre. Les équations publiées restent celles du pas, sans stockage fictif. Une zone à volume nul ne mémorise pas de masse : entre deux pas, sa pression n’est définie que par cette règle de maintien. [Numérique](model/07-numerics.md#premier-pas-transitoire-euler) Les pertes terminales fixes GasLib (`pressureLossIn/Out`) d’un régulateur en service sont exactes, sans régularisation : l’échelon de 0 à 2 kg/s et les écarts imposés à moins de 100 Pa de la perte totale convergent. [Éléments](model/03-elements.md#régulateur-en-service)
- Le [rejeu à commandes modifiées](validation/transient/c05/echelle40/README.md) maintient les débits de la nomination au départ. Il nécessite de relever 38 plafonds nodaux et d’autoriser un débit inverse pour admettre le point calculé. Ces adaptations sont déterminées après calcul. Même avec ces limites, deux nœuds sont sous le minimum à 4 h 25.
- Sur le 4 197, la [lecture stricte des dérivations](../../scripts/r08-4197/nominations.md) écarte les 2 859 nominations pour un départ stationnaire. La dérivation imposée au régulateur 110 ne possède aucun chemin admissible pour alimenter son secteur après les fermetures obligatoires. En accordant un stock initial favorable, la [borne sous Papay isotherme](../../scripts/r08-4197/inventory.md) et la coupure du 28 excluent ensemble 2 843 cas sur 24 h. Les seize autres ne sont pas déclarés réalisables.
- Sur GasLib-4197, distinguer la [variante stationnaire N12](../../scripts/r08-4197/transit.md), le calcul initial ci-dessous et la [journée de transport C05](validation/transient/c05/README.md). Pour `hot_2476`, les [deux dérivations imposées](../../scripts/r08-4197/structural.md) contredisent la topologie sous l’interprétation stricte des fichiers. Les variantes à commandes inventées ne résolvent pas cette contradiction.

- GasLib-4197, stationnaire : le réseau complet du scénario `hot_2476` est calculable, mais seulement sous des hypothèses d'étude qui ne sont pas des données publiées (`study` de `gazflow-io`, test `steady_gaslib4197_global`). Ses 11 sources publient des grandeurs globales sans composition ; le noyau les transporte comme pseudo-constituants (mélange par débits molaires, règle de Kay, Papay alimenté par le mélange local, soutirages en volume normal convertis avec la masse volumique normale du mélange). Les hypothèses sont : des commandes « tout ouvert » inventées pour l'étude (vannes ouvertes, stations en by-pass sauf une arrêtée parce qu'un chemin sans perte relie déjà ses ports, régulateurs en by-pass ou grand ouverts sans consigne), une pression de référence posée à la borne haute publiée de la source de plus fort débit, et le gaz des 32 sorties qui injectent repris de la source la plus proche en distance de graphe (`injection_gas`). Ce n'est donc pas un point d'exploitation : 698 des 4 197 pressions dépassent leur borne publiée, ce que l'étude affiche sans le masquer. Restent à établir des commandes réalistes (consignes de régulateurs, configurations de stations) et la validité du gaz repris par les injections. Si l'étude fournit des compositions molaires à la place, les sources restent converties avec la `normDensity` de GasLib et les sorties avec la masse volumique de l'équation d'état : ces deux bases peuvent diverger. Autres limites : viscosité constante à déclarer, pas de couplage thermique ni de table en gaz global. L'import strict en kg/s exige des densités déclarées pour les enveloppes en volume des ouvrages. [Qualité et énergie](model/06-quality-energy.md) · [Diagnostic 4197](validation/diagnostics/gaslib4197-fixed-loss-branches/README.md)
- Sur GasLib-4197 en transitoire, les consignes volumiques utilisent la masse volumique normale du mélange local au début du pas. Le couplage thermique et les tables restent refusés pour ce gaz global. La [journée sans réduction](validation/transient/c05/README.md#journée-sans-réduction-du-17-décembre-2026) atteint 86 400 s avec 24 sorties horaires et 701 pressions nodales hors limites au terme. Le [calcul à 256 parcelles par conduite](validation/transient/c05/README.md#refus-à-256-parcelles-du-17-décembre-2026) s’arrête après 81 225 s dans `pipe_1213`. La comparaison complète des deux politiques reste refusée. Les premiers essais interrompus ne décrivent plus la durée atteinte sans réduction. [Transport et fusion des tranches](model/06-quality-energy.md#fusion-des-tranches-à-lentrée)
- Un écart de masse de parcelles a été observé une fois sur GasLib-4197 à 21 600 s sur `pipe_3424` (−9,7·10⁻⁹ kg pour une tolérance de pas de 2,3·10⁻¹⁰ kg). La conduite (513 m, une maille, environ 9 200 kg) est presque en cul-de-sac. L'écart vaut 10⁻¹² de sa masse et 10⁻⁸ de la masse échangée dans le pas ; la tolérance d'arrondi est proportionnelle au stock, non à la masse échangée. Rien ne démontre un défaut de transport : l'écart relève de l'arrondi accumulé ou du résidu de bilan des mailles. Le pas est refait à 150 s sans autre conséquence, le cas ne s'est pas reproduit depuis la correction des classes, et la tolérance n'est pas modifiée.
- Réduire le pas de temps crée plus de parcelles de gaz. Sur GasLib-4197, un plafond de 256 parcelles par conduite suffit à 300 s, mais arrête la journée à 150 et 75 s. Un plafond de 1 024 la laisse finir. L'écart de pression entre grilles, 210 Pa au plus, ne décroît pas sur la nomination 2476. [Essai](validation/transient/c05/pas55/README.md)
- L'hydraulique et la composition du gaz sont [résolues ensemble](model/06a-transient-quality-coupling.md#prédire-la-composition) à chaque étage. Trois [solutions exactes](validation/transient/couplage56/README.md) le vérifient sur une conduite. Aucune mesure ne le confirme sur un réseau réel. Les calculs transitoires à composition variable publiés avant le 23 décembre 2026 emploient l'ancien couplage, en retard d'un pas. Ils n'ont pas tous été refaits.
- Un tronçon isolé par la fermeture d'un organe garde la pression de cet instant, connu à un pas près : jusqu'à 69 Pa d'écart entre grilles sur GasLib-4197. [Essai](validation/transient/c05/composition56/README.md)
- Un saut instantané de débit à l'instant initial crée une erreur de masse injectée d'ordre un : 85 kg pour un saut de 0 à 2 kg/s avec un pas de 120 s. Une rampe l'évite.
- Une journée de 24 h est obtenue sur GasLib-582, sous un scénario synthétique à faible débit (la nomination publiée `mild_618` n'a pas de stationnaire) : elle éprouve la tenue numérique et le bilan de masse, non un soutirage réaliste. [Journée GasLib-582](model/07-numerics.md#journée-complète-sur-gaslib-582-lot-2c)
- Organes pilotés : la sélection entre consigne et limites d'un régulateur ou d'une station se fait dans Newton, et l'unicité de la solution n'est pas démontrée dans un maillage à plusieurs organes pilotés. Le recyclage est quasi stationnaire (pas de dynamique anti-pompage), la marche et l'arrêt passent par une rampe de durée déclarée, et l'instant d'une bascule de mode n'est localisé qu'à la taille du pas, contrairement à celui d'un événement conditionnel. [Organes pilotés](model/10-organes-pilotes.md)
- Sur le [moteur installé](validation/transient/b13/pointes/campagne/cli.md), la table donne des médianes inférieures à 10 s sur les deux premières rampes à 60 bar abs. Les deux suivantes dépassent 10 s et les quatre ont un dépassement de pression. Le [contrôle à 53 bar abs](validation/transient/b13/pointes/campagne/consigne.md) reprend les mêmes débits prescrits, avec des stocks initiaux différents.

- Le [banc de 24 h sur 135 nœuds](validation/benchmarks/d14-full-networks/README.md) reste au-dessus de 2 s avec un pas maximal de 300 s. Les anciennes mesures à huit fils et les paires récentes à deux fils relèvent de protocoles différents. Le [test horaire](validation/transient/b13/README.md) sur rampe lente ne couvre pas les manœuvres rapides. Pour TR-BDF2 adaptatif, le doublement reste le contrôle d’erreur par défaut et la paire embarquée est optionnelle. [Réglages du noyau](model/00-conventions.md)
- Les cas externes ont une portée propre. Cha09 couvre des profils transitoires de pression et de débit. La référence TRR154 GasLib-11 exploitée couvre l’hydraulique initiale. La fermeture et la base massique des courbes du triangle d’Osiadacz restent à documenter pour une comparaison qualifiante. Les cas rouges, partiels et en attente sont détaillés avec leur cause. [Références transitoires](validation/transient/README.md) · [Matrice de validation](validation/README.md)
- L’[anticipation cyclique D04](../testing/anticipation-d04.md) est vérifiée sur une conduite isotherme périodique. Les intervalles d’estimation portent sur l’état initial. La prévision reste déterministe, les franchissements sont échantillonnés et le temps de reprise à froid est compté séparément.
- Le [service de planification multi-périodes](validation/planning/c11.md) compare des menus d’achat massiques sur un état fourni. Les tarifs, la demande, les choix disponibles et les manœuvres sont des entrées d’étude. Le rejeu contrôle les états calculés et conserve les rejets. Les résultats renseignent la faisabilité des plans retenus dans le modèle et la dépense de la période. La preuve se limite à une énumération entière et à des cas hydrauliques synthétiques. Le [contrôle de livraison](validation/planning/c11-service.md) accepte un débit au travers d’une dérivation de station uniquement avec un historique vérifié. Sur une sortie dont le débit initial est inconnu, la comparaison massique TR-BDF2 reste indisponible.
- Deux programmes de journée n’aboutissent pas au même état à minuit. En stockage à relaxation thermique, le gaz n’a pas fini de revenir à la température de la paroi : sur [GasLib-582 à 6 h](validation/planning/matin55/README.md), le stock reste de 2 à 3 kg sous le nominal et diffère de 0,8 kg entre suites. Le stock ramené à la température de référence est comparé au nominal avec une tolérance tirée de la résolution de Newton (borne lâche, dominée par le stationnaire) ; entre suites, l’écart de stock est valorisé au prix du gaz et le classement n’est déclaré que si cet enjeu reste sous la plus petite marge de coût. Sur ce banc, un choix écarté en réalisation n’a pas de regret calculable. Si la clôture rend le classement indécidable, un écart de coût nul ne confirme pas le choix. Les fiches [decision38](validation/planning/decision38/README.md), [actif40](validation/planning/actif40/README.md), [replan42](validation/planning/replan42/README.md), [replan49](validation/planning/replan49/README.md), [replan50](validation/planning/replan50/README.md), [regimes54](validation/planning/regimes54/README.md), [report55](validation/planning/report55/README.md) et [c12-day582](validation/nominations/c12-day582/README.md) exigent encore des stocks de clôture égaux (`check_stock` à 10⁻⁸ en relatif, ou écart terminal de 1 kg), en stockage isotherme ; recalculées en relaxation, elles devront passer au même critère.
- Les [vues liées](../testing/transient-analysis-b10.md) utilisent les sorties publiées et le bilan des pas acceptés. Un minimum situé hors de ces sorties ne fournit pas un état complet. Un profil de chemin suit les connexions du réseau, indépendamment du sens d’écoulement. Toute limite issue du réseau nécessite la révision correspondante.
- Sur une fenêtre de moins de 1 000 pixels, la navigation se superpose au contenu. Les tableaux détaillés peuvent nécessiter un défilement horizontal à l’intérieur du tableau.
- Le plan J/J+1 utilise un état hydraulique complet fourni ou une reconstruction stationnaire explicitement demandée, sur la même révision. Les prévisions D03 figées complètent les soutirages sans nomination. Leur conversion dépend de la part de série affectée à chaque nœud et du PCS massique déclaré. Les scores horaires D03 ne qualifient pas les échéances J et J+1. L’énergie d’entraînement couvre les périodes encadrées par des observations disponibles. La valorisation C09 exige une reconstruction stationnaire en qualité, un bilan de provenance complet et des charges déclarées. La comparaison contrôle tous les pas acceptés jusqu’à la coupure, ainsi que les livraisons entre sorties. Le bilan C04 renseigne l’énergie PCS totale du stock sur le réseau. L’écart de coût requiert des stocks comparables en masse et en énergie PCS. Si ce bilan énergétique manque ou si un bloc ancien chevauche la coupure sans empreinte intermédiaire, l’écart de coût reste indisponible. Dans ce dernier cas, la concordance du passé reste aussi indisponible. Les résultats individuels demeurent consultables. Une nomination C10 sans date d’émission conserve un horaire de réception inconnu. Un plan interrompu n’a pas de stock final. [Recette du plan J/J+1](../testing/transport-plan-c10.md)
- L’initialisation par estimation D08 porte sur la conduite du banc D04, reconstruite au début physique de J et encore exploitable à la décision. Le calcul du plan impose la pression d’entrée issue de cet état et prend ses soutirages dans les nominations ou la prévision datée. Les incertitudes de l’état D04 ne se propagent pas en intervalles d’incertitude du plan. [Recette sur état estimé](../testing/transport-plan-d08.md)
- La [chronologie](../testing/transient-timeline-b09.md) utilise les règles du fuseau disponibles dans le navigateur. Le dossier conserve l’origine UTC, la source déclarée et les secondes physiques. L’intégrale du profil est une demande prescrite, distincte du bilan effectivement simulé. Une journée datée ne détermine aucune règle contractuelle à elle seule.
- Dans l’[éditeur](../testing/network-editor-b08.md), le contrôle de composantes porte sur la connectivité et les références désignées. Il ne préjuge ni de l’ouverture des organes ni de la faisabilité hydraulique. Les coordonnées sont dessinées en longitude et latitude. La séparation d’une conduite conserve la longueur totale et ajoute un nœud, ce qui peut modifier le maillage. Les résultats restent attachés à leur réseau de calcul.
- Le format d'import par tables CSV (`gazflow-tables/1`, [fiche](../architecture/import-tables.md)) décrit un réseau et un cas stationnaire sans passer par GasLib. Les tables de points des machines et des entraînements complètent les coefficients polynomiaux. Les pressions relatives, les débits volumiques aux frontières hors conditions normales du noyau, les débits en énergie, les profils temporels, les événements et les options de calcul ne font pas partie de cet échange. Les débits volumiques normaux utilisent les conditions de référence du noyau et un statisme de régulateur absent vaut zéro : ces deux défauts sont rapportés par l'importeur. L'ordre des éléments suit celui des fichiers, qui peut différer de celui d'un fichier GasLib d'origine (écart d'arrondi seulement). L'exemple versionné de GasLib-11 reprend les commandes de l'étude `gaslib11-service.json`, qui sont des commandes d'étude et non des données publiées.

Les ouvrages de terrain, les données importées et les conditions contractuelles doivent être qualifiés pour chaque étude. GazFlow sert à simuler et comparer des scénarios hors ligne. Les fonctions de commande en temps réel, de surveillance SCADA et de certification d’exploitation sortent de son périmètre.

L’approbation sur un serveur protégé porte sur une version précise de l’archive examinée. Le repère abrégé peut être partagé par plusieurs études et sert au filtrage de la liste récente. Les liens et l’ouverture directe utilisent l’identifiant complet. Les critères scientifiques demeurent ceux du modèle et du banc associés à l’étude. [Circuit de décision D06](../testing/access-and-restore-d06.md)

La synthèse GasLib-40 importée dans les archives est un document local déclaratif. L’interface contrôle la cohérence interne de ses indicateurs. La lecture des journaux, le rejeu de la simulation et l’approbation d’une archive serveur relèvent de leurs propres contrôles. Les plages de combustible valent pour les deux conduites simulées et les méthodes d’intégration du protocole. Les coûts et l’optimalité restent hors de cette comparaison. [Protocole GasLib-40](validation/transient/b14/choix40.md)

Le [domaine de la corrélation de Bukacek](validation/hydrates-e08/rosee/bukacek/README.md)
commence à 288,706 K et ne recouvre pas le profil R23 qui s'arrête à
284,01 K. Fournir le point de rosée local et son incertitude.

Le profil R23 ouvert dans les archives reprend les états déclarés par le fichier et vérifie leur cohérence ainsi que la continuité des tronçons. Les comparaisons de température concernent exclusivement le scénario modélisé de refroidissement du méthane avec de l’eau pure. Une possibilité physique ne quantifie ni eau libre ni dépôt d’hydrates. L’usage est limité à la lecture d’études hors ligne. [Hypothèses et interprétation E08](model/hydrates-e08.md)

Sur une conduite isolée, l’[estimation hors ligne D02](model/12-offline-estimation.md) reconstruit deux pressions et un débit pour une conduite quasi stationnaire de coefficient connu. Sa vérification s’appuie sur une solution analytique. Cette vérification ne s’étend pas à l’observabilité d’un réseau maillé, aux commandes d’ouvrages et aux régimes transitoires. Les intervalles publiés sont des diagnostics de confiance du modèle et la validation sur un réseau instrumenté reste ouverte. Ils sont très conservateurs, et le critère de couverture d’au moins 90 % ne contrôle pas leur largeur. Le drapeau de conflit entre sondes n’est pas corrigé pour le nombre de comparaisons. En simulation, il se lève sans défaut dans environ 16 % des fenêtres de 15 min à la seconde. L’incertitude de l’offset de calibration est asymptotique et suppose des écarts indépendants ; le calage exige au moins dix coïncidences. Le résidu de fenêtre est corrigé des deux degrés de liberté de la droite. Un débit déclaré sans écart-type est traité comme exact par l’estimateur de conduite, car l’archive figée de la recette R12 le déclare ainsi ; le maillage exclut une injection sans écart-type déclaré.

L’[estimation sur réseau maillé](model/estimation-d02-mesh.md) accepte
plusieurs boucles couplées sur un réseau passif horizontal. Elle exige
une topologie fixe, des coefficients connus et les injections aux nœuds
hors référence connues ou mesurées. Elle peut refuser la reconstruction
si les pertes ne s’équilibrent pas sur toutes les boucles en 256 passages.
La [recette synthétique](../testing/estimation-d02-multiloop.md) ne couvre
ni le stockage dynamique ni les machines actives. Sur un autre
banc, le [transfert entre deux scénarios H₂-SimNet](validation/series/h2-simnet-transfert/README.md)
dépasse le plafond d’erreur de 0,5 kg/s malgré une bonne couverture
moyenne. La prévision et la reconstruction d’état en exploitation restent
à qualifier séparément.
