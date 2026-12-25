# Relecture scientifique et technique du 24 décembre 2026

Relecture du commit `678d500` de `main`, par domaine : thermophysique du gaz, régime permanent,
régime transitoire, stations et recherche de nominations, estimation et études, serveur et
intégration continue. Chaque constat a été recalculé de façon indépendante avant d'être retenu.
Cette page donne ce qui a été vérifié, ce qui a été corrigé, ce que les corrections changent dans
les résultats, et ce qui reste ouvert. L'[audit de la version 0.2.0](audit-2026-12.md) reste la
référence des constats `A-…`.

## 1. Ce qui a été recalculé et trouvé juste

| Domaine | Contrôles indépendants |
|---|---|
| Conduite | Forme intégrée p₁² − eˢ·p₂² avec longueur équivalente et signe du dénivelé, redérivée et intégrée numériquement ; cas `v1_incline` retrouvé au bit près ; pression moyenne en ⅔ ; terme d'accélération. |
| Frottement | Colebrook en cinq pas de Newton égal à la solution convergée à 9·10⁻¹⁶ pour Re de 2·10³ à 3·10⁸ ; Hofer ; laminaire et raccord C² au débit nul. |
| Solveur permanent | Signes des bilans nodaux, jacobien par nombres duaux cohérent avec le résidu, recherche linéaire d'Armijo, complémentarités du clapet et du régulateur. |
| Thermique permanente | Profil exponentiel, chaleur échangée, fermeture énergétique par le cp sécant, mélange aux nœuds. |
| Gaz | Adaptateur GERG-2008 (unités, dérivées, Joule-Thomson, vitesse du son, κ) ; ISO 6976:2016 (PCS du méthane recalculé : 37,779 MJ/m³ en 15/15 et 39,828 MJ/m³ en 25/0) ; mélanges en bilans molaires ; conditions de référence ; différentiation automatique ; diagnostic d'hydrates. |
| Transitoire | Continuité conservative ; quantité de mouvement en p² avec gravité par facteur intégrant ; coefficients TR-BDF2 et estimateur embarqué ; plancher de CFL inverse ; bilan de masse refermé à 5·10⁻¹² kg sur 6,8·10⁴ kg par une réimplémentation indépendante ; décharge de cuve ; tube ouvert. |
| Stations | Hauteur isentropique à moins de 0,2 % de la compression exacte GERG ; carte turbo et marges ; piston ; entraînements ; bilan de masse avec carburant ; dérivées du NLP ; aucune affirmation d'optimalité ou d'infaisabilité plus forte que ce que le code démontre. |
| Études | Propagation d'incertitude de la conduite D02 ; maillage ; comptage en énergie E04 ; prévision D03 sans fuite entre sélection et période réservée, métriques justes ; bornes de la surveillance. |
| Serveur | Lecture des archives, traversée de chemin impossible, authentification en temps constant, calculs hors du runtime asynchrone, aucune panique sur entrée utilisateur dans `server` et `io`. |

## 2. Corrections et effet sur les résultats

### 2.1 Corrections qui changent un résultat de calcul

| Sujet | Avant | Après | Effet |
|---|---|---|---|
| Température de refoulement des stations | Forme fermée T₂ = T₁[1 + (rᵉ − 1)/η], exacte en gaz parfait seulement | Bilan d'enthalpie h(p₂,T₂) = h₁ + H/η avec l'EOS | −2,8 à −4,7 K en gaz réel entre 30 et 85 bar. 50 → 70 bar, 15 °C, η = 0,80 : 319,95 K → 317,15 K (exact GERG 317,17 K). Point GasLib-11 en méthane : 322,662 K → 322,069 K. Hauteur, puissance et carburant inchangés. Touche les études thermiques avec stations en service et les stations à plusieurs étages en gaz réel. [Stations](model/04-stations.md) |
| Vanne Cv | Rapport cp/cv du gaz réel | Exposant isentropique κ = ρc²/p | Méthane à 70 bar et 15 °C : cp/cv = 1,584, κ = 1,402, débit étouffé surestimé de 6,3 % auparavant. À 85 bar et 15 °C, ou 70 bar et 0 °C, le calcul sortait du domaine CEI et échouait ; il aboutit. Gaz parfait inchangé au bit près. [Vanne Cv](model/03-cv.md) |
| Viscosité avec hydrogène | Bascule de loi dès la première trace d'H₂ (saut de −4,7 à −7,5 %) ; refus des gaz contenant He, O₂, CO, H₂O, H₂S, C₇ à C₁₀ | Raccord linéaire entre 0 et 1 % d'H₂ ; les 21 espèces acceptées | Les 15 points de validation sont inchangés (écart maximal 4,04 %). Seuls les gaz à moins de 1 % d'H₂ changent : au plus 1,5 % de Δp en conduite lisse, négligeable en régime rugueux. [Gaz](model/01-gas.md) |
| Fenêtre de l'estimateur D02 | Carré moyen pondéré des résidus Σwr²/Σw, sans compter les deux coefficients de la droite | Facteur n/(n − 2) | Seules les demi-largeurs de la fenêtre changent, par rejeu. Recettes R12 et maillage : +0,5 à +0,7 % (R12 : 2 720,805 → 2 739,846 Pa ; profil périodique : 2 707,374 → 2 723,144 Pa ; cinq réserves : +0,53 à +0,78 % ; maillage : 1 305,965 → 1 312,604 Pa en moyenne). Série D02 dynamique : +0,8 % en médiane par trame, jusqu'à +8,4 % sur une trame ; sept trames reçoivent `wide_interval`. Erreurs, refus, couvertures et verdicts inchangés. [Estimation](model/12-offline-estimation.md) |

Aucun cas de `validation/cases` ne contient de station ni de vanne Cv. Les études de stations
publiées utilisent un gaz parfait et restent identiques. Les démonstrations GasLib-11 sont
isothermes à un étage, et les journées GasLib-4197 ont leurs stations à l'arrêt ou en dérivation :
ce correctif ne change pas leurs chiffres. Le stockage à relaxation thermique, devenu la loi par
défaut des conduites le 24 décembre, les change en revanche
([stockage des conduites](model/02-pipe.md#stockage-à-relaxation-thermique)).

### 2.1 bis Option ajoutée sans changer le calcul par défaut

| Sujet | Avant | Après | Effet |
|---|---|---|---|
| T1, célérité des transitoires rapides | Stockage isotherme seulement : célérité c_T, y compris avec la thermique couplée (décalée d'un pas) | Option `model_options.pipe_storage: isentropic` : chaque point de conduite stocke sur l'isentrope GERG de son état de départ, célérité c_s ; plancher de CFL inverse et maillage par défaut suivent c_s ; refusée avec `thermal` | Défaut identique au bit près (option omise de l'estampille ; suites de tests et validation rapide inchangées). Fermeture brusque de 20 kg/s sur 2 km de DN500, méthane à 70 bar : saut à la paroi 34 553 Pa en isotherme (ρc_TΔv = 34 562 Pa) et 43 528 Pa en isentropique (ρc_sΔv = 43 503 Pa), soit +26 % ; retour de l'onde 11,92 s contre 2L/c_T = 11,79 s et 9,46 s contre 2L/c_s = 9,37 s ; défaut de bilan ≤ 1,2·10⁻¹⁶ du stock. Domaine : quelques minutes, sans échange thermique. [Stockage isentropique](model/02-pipe.md#stockage-à-relaxation-thermique) |

Note du 25 décembre 2026 : cette option n'est plus le moyen d'obtenir la célérité des
transitoires rapides. Le stockage à relaxation thermique est devenu la loi par défaut et donne
`c_s` aux manœuvres rapides et `c_T` aux variations lentes sans réglage ; `isentropic` reste une
limite sans échange, sur demande. L'estampille nomme désormais toujours la loi, y compris
`isothermal` ; son absence, dans une estampille antérieure, vaut `isothermal`
([stockage des conduites](model/02-pipe.md#stockage-à-relaxation-thermique)).

### 2.2 Corrections sans effet sur les valeurs publiées

- **Surveillance** : une minute dont le bilan de masse est nettement négatif (résidu + demi-largeur
  sous la garde) passe en abstention au lieu d'être déclarée saine. Les chaînes 40, 42, 45, 46 et 47
  rejouées donnent les mêmes verdicts.
- **Calage** : χ², degrés de liberté et p-valeur publiés ; avertissement quand rugosité et rendement
  sont calés sur la même conduite, et au-delà d'un conditionnement normalisé de 30 ; intervalles
  bornés aux bornes déclarées. Les valeurs calées sont inchangées. Ces champs ne sont pas encore
  exposés par l'API.
- **GERG** : une racine de type liquide (sous la température pseudo-critique de Kay et au-dessus de
  sa densité) est refusée au lieu d'être publiée. Le gaz de transport jusqu'à 150 bar et 220 K reste accepté.
- **Sources de table dépendantes** : message d'erreur exact au lieu de « hors du simplexe ».
- **Dénivelé supérieur à la longueur** : refusé à la validation du réseau.
- **Serveur** : CORS permissif retiré ; en mode anonyme, `Host` inattendu et `Origin` tierce refusés ;
  mailles, durée et nombre de pas bornés avant allocation ; un gros résultat n'est plus resérialisé
  sur un fil du serveur ; verrou de base empoisonné récupéré ; erreurs 413 et JSON au format commun ;
  l'éditeur enregistre un réseau de plus de 2 Mio (GasLib-4197 en pèse 2,26). Voir
  [déploiement](../../deployment/README.md).
- **Front** : couche d'appels vers des routes v1 disparues retirée (8 400 lignes), erreurs HTTP en français.
- **Intégration continue** : mesure de vitesse en tours alternés base/tête, décision sur la médiane
  des rapports, bloquante sur les demandes de fusion seulement. Voir [tests](../testing/README.md).

### 2.3 Révision du protocole figé de la série D02 dynamique

Les sources de l'estimateur D02 (`state_estimation.rs` et `state_estimation/mesh.rs`) sont figées
par empreinte dans le protocole de la [série D02 dynamique](validation/series/d02-dynamic/README.md).
Sur décision de l'auteur, ce protocole a été révisé le 24 décembre 2026 pour appliquer trois
corrections : seules les empreintes des deux sources changent, les critères, cas, référence et refus
attendus restent identiques. Les deux tirages publics ont été rejoués : les quatre comparaisons
passent toujours. La version précédente se reproduit à la révision `0560cddf`.

- **E-09, fenêtre** : facteur n/(n − 2) sur la variance résiduelle (voir 2.1 pour les chiffres).
- **E-07, calage d'offset** : au moins 10 coïncidences au lieu de 3. Les recettes en utilisent 118 à
  120 : aucun résultat ne change.
- **E-08, maillage** : une injection d'écart-type nul est exclue, comme une pression, et l'instant est
  refusé (`FlowMissing`) ; en reconstruction, elle est traitée comme non observée. Aucune recette ne
  déclare d'injection à écart-type nul. Sur la conduite unique, un débit d'écart-type nul reste
  accepté comme exact : l'archive figée de la recette R12 le déclare ainsi, et un refus ou un
  plancher changerait cette recette. Ce reste est documenté dans le [modèle](model/12-offline-estimation.md).

## 3. Constats ouverts

Aucun n'invalide un résultat publié. Ils bornent le domaine d'emploi ou désignent une amélioration.

| Réf. | Constat | Ordre de grandeur | Suite proposée |
|---|---|---|---|
| T2 | Le sol est une seule capacité en couronne. | Flux au sol après un échelon, par rapport à une diffusion radiale fine : 0,19 à 1 h, 0,71 à 1 jour, 1,22 à 7 jours, 1,31 à 30 jours. | Couronne en anneaux log-espacés. |
| T3 | Le plancher absolu de débit de l'erreur locale (10⁻⁶ kg/s) force de petits pas quand un débit s'inverse. | Pas de l'ordre de 6 s au lieu de 190 s sur une inversion de 10 kg/s (estimation). | Plancher relatif à un débit de référence. |
| T4 | Le stock par maille est un trapèze sur ρ. | −0,2 % pour 70 → 60 bar dans une maille, −0,9 % pour 70 → 50 bar. | Moyenne exacte sur le profil en p². |
| T5 | Le maillage par défaut (45,6 km en Euler, 13,4 km en TR-BDF2) vient du plancher de CFL inverse, sans critère de précision spatiale. | — | Fixer `max_cell_length_m` pour étudier un front. |
| P-2 | Le critère de pas de Newton accepte un pas amorti. | Niveau de l'arrondi sur les cas essayés. Exiger le pas complet fait échouer deux essais à tolérance 10⁻¹¹. | Plancher d'arrondi explicite. [Numérique](model/07-numerics.md) |
| P-3 | Les lignes de conduite sont mises à l'échelle par une pression de référence globale. | 0,2 à 2 % d'erreur admise sur le frottement d'une conduite à 1 bar dans un réseau à 67 bar. | Échelle par zone de pression. |
| P-4 | Une maille par conduite en permanent. | 0,012 % de Δp à 250 kg/s sur 100 km de DN900 plat ; 0,34 % avec 300 m de dénivelé et une sortie à 23 bar. | Découpage automatique ou indicateur de Richardson. |
| S-2 | En N-1 à commandes fixes, une machine en panne arrête la station sans by-pass. | Un verdict « sortie isolée » peut venir du modèle. | By-pass forcé quand la station en déclare un. |
| S-3 | La marge de puissance des entraînements saute quand la puissance franchit zéro. | Convergence d'IPOPT seulement. | Raccord lisse. |
| S-4 | Un piston de couple maximal nul ne peut jamais comprimer (`compressor_2` de GasLib-582). | — | Le dire dans la fiche piston. |
| S-5 | Les preuves d'infaisabilité sont structurelles (îlotage, bilan global). | Une capacité limitée par les pressions reste « non résolue ». | Preuve par coupe de flot sur la relaxation. |
| S-6 | La perte au port de refoulement prend la masse volumique à la température d'aspiration. | Perte dynamique sous-estimée d'environ 10 %, quelques centièmes de bar. GasLib-24 et 582 seulement. | Inconnue locale ou point fixe. |
| G2 | Le facteur 0,95 du terme dilué de la viscosité avec H₂ n'a pas pu être relu dans la source. | H₂ pur à 298 K et 1 bar : 8,39 µPa·s contre 8,90 de référence. Validation au-dessus de 10,7 bar seulement. | Relire l'article, ajouter des points dilués. |
| G4, G7 | Papay, AGA linéaire et le domaine étendu de GERG ne déclenchent aucun avertissement. | H₂ pur à 70 bar sous Papay : Z = 1,000 contre 1,043. | Publier un avertissement depuis l'assemblage des résultats (les fonctions de domaine existent). |
| E-04 | L'estimation ne désigne pas la sonde fautive. | — | Plus grand résidu normalisé à partir de trois sondes. |
| E-05 | Un seul ancrage en conflit lève le drapeau de la fenêtre. | Fausse alerte simulée, trois sondes sans biais : 0,1 % pour 5 ancrages, 16 % pour 900. | Seuil de Šidák. |
| ING-05 | L'assemblage parallèle n'est activé dans aucune étude. | Gain estimé de 1,3 à 1,6 à quatre fils sur les grands transitoires. | L'activer au-delà d'un seuil de mailles, avec l'essai d'égalité séquentiel/parallèle. |
| ING-02 | Pas d'annulation d'un calcul quand le client se déconnecte ; lecteur cartographique sans délai maximal. | — | Jeton d'annulation, délai. |
| ING-13 | Pas d'audit des dépendances en CI. | — | `cargo-deny`. |

Les limites de portée correspondantes sont reprises dans [limitations](limitations.md).
