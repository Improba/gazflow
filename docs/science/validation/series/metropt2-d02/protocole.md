# D02 · Estimation instantanée sur MetroPT2

La pression du panneau pneumatique `TP3` et le débit volumique `Flowmeter` sont deux voies instrumentées distinctes de MetroPT2. Elles sont masquées ensemble. À chaque date enregistrée, l’estimateur reçoit uniquement `TP2` (pression du compresseur, bar), `Oil_temperature` (°C) et `Motor_current` (A) sur la même ligne. `Reservoirs`, les pressions du sécheur, les commandes, les alarmes et `Caudal_impulses` sont exclus. Aucune identité algébrique, aucun bilan de masse ni aucune conversion densité-débit n’est utilisée. La série mesure un module d’air comprimé embarqué. Elle fournit un témoin empirique d’estimation de voies masquées, sans qualification d’un réseau gazier maillé. [MetroPT2 v2, INESC TEC](https://doi.org/10.5281/zenodo.7766691) · [Description des capteurs, §2](https://link.springer.com/article/10.1007/s41060-026-01039-3)

## Extraits et chronologie

Le fichier `MetroPT2.csv` est annoncé à 1 209 663 443 octets, sous CC BY 4.0, MD5 `056e04fd1874eaef4697d6b6657502c3`. Le lecteur exige des réponses HTTP 206 de 524 288 octets à partir des positions fixées en octets, sans télécharger 1,2 Go. L’empreinte MD5 du fichier complet reste celle publiée. Les SHA-256 sont calculés localement pour chaque plage, le plan et les produits dérivés. Aux deux frontières de chaque plage, une ligne dont l’intégrité ne peut pas être vérifiée par son séparateur est écartée. Les horodatages du fichier sont conservés sans fuseau imposé, contrôlés strictement croissants à l’intérieur de chaque extrait et entre extraits. Les trous sont comptés et les observations restent sur les lignes d’origine.

| Phase | Début des plages de 524 288 octets |
| --- | --- |
| Ajustement | 0, 12 096 634, 24 193 268 (environ 0 %, 1 %, 2 %) |
| Calibration des intervalles | 60 483 172, 120 966 344 (environ 5 %, 10 %) |
| Test réservé | 302 415 860, 604 831 721, 907 247 582 (environ 25 %, 50 %, 75 %) |

Ces positions échantillonnent différentes périodes sans tri par valeur, sans recherche préalable du régime et sans utiliser les rapports de panne. Des instants voisins restent autocorrélés. Les trois blocs de test sont rapportés séparément. Chaque ligne complète est conservée. Une valeur non finie ou un champ absent ou inattendu rend l’extrait irrecevable.

## Estimation et critères fixés

Les trois entrées sont centrées et réduites sur l’ajustement, avec écart-type de population. Une variance d’entrée nulle entraîne le refus. Une régression ridge quadratique par cible utilise les trois termes linéaires, les trois carrés et les trois interactions. La pénalité est `0,001 × nombre de lignes d’ajustement`, sans pénaliser l’interception. Aucune fenêtre de valeurs futures ou passées n’alimente le prédicteur. Le débit prédit peut être négatif, par transparence car le sens et la référence volumique ne sont pas caractérisés ici. Les résidus absolus de la seule calibration fixent la demi-largeur par cible, au rang entier supérieur de `0,90 × (n + 1)` sur n valeurs, avec au moins 30 valeurs. Le résultat est conditionné par les régimes observés et aucune garantie de couverture n’est déduite sous autocorrélation.

La référence fixe est la médiane mesurée pendant l’ajustement. La persistance réutilise la dernière estimation instantanée dans le même bloc lorsqu’elle date de plus de 0 s et d’au plus 2 s. Elle ne reçoit aucune valeur cible et ne traverse aucun trou de plus de 2 s. Les trois MAE sont également comparées aux dates où la persistance est disponible. La prédiction courante doit battre strictement les deux références en MAE sur ces dates. Il faut au moins 95 % de dates communes et au moins 90 % de cibles couvertes par l’intervalle sur l’ensemble des estimations courantes. Les critères sont identiques pour les deux voies. Les comparaisons par bloc, le biais, la largeur et le p95 d’erreur absolue restent descriptifs. Aucun seuil métrologique de Pa, de débit massique ou de sécurité n’est déduit.

Le modèle et ses demi-largeurs sont figés avant acquisition du test. La séparation du test écrit deux artefacts distincts. Le processus d’estimation ouvre seulement les entrées masquées et le modèle scellé. L’évaluateur vérifie leurs empreintes et le journal des prédictions avant de lire les cibles. Le code `1` dénote un échec d’un critère et conserve le résultat. Le code `2` indique un refus du lecteur.
