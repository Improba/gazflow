# Calibration stationnaire multi-instant

Le noyau v2 estime la rugosité absolue `ε` en mètres ou le rendement hydraulique `η` sans dimension sur des groupes de conduites nommées. Toutes les conduites du groupe partagent le paramètre. Le rendement agit sur le frottement selon `λ_eff = λ / η²`. L'appelant déclare les groupes, leurs bornes strictement positives et leurs valeurs initiales. L'optimisation utilise `z = ln(θ)` et conserve les bornes correspondantes en logarithme. Une conduite ne peut appartenir qu'à un groupe par type de paramètre.

## Mesures et objectif

Chaque observation contient l’identifiant du nœud ou de l’organe, la grandeur, la valeur, l’unité, l’écart-type dans cette unité et un instant RFC 3339. L’instant doit coïncider exactement avec un état de conditions aux limites déclaré. Deux écritures avec des décalages horaires différents qui désignent le même instant sont équivalentes. Chaque ligne refusée conserve son numéro d’origine, son identifiant, son horodatage fourni et le motif. Les mesures admises restent traçables par ligne dans les résidus.

Les pressions sont exprimées en Pa ou en bar, avec une base absolue ou relative déclarée. Pour une pression relative, la pression atmosphérique absolue est obligatoire. Cette pression s’ajoute à la valeur convertie. L’écart-type subit seulement le changement d’unité. Le débit suit le sens de l’organe `from → to`. Une observation en m³/s normal fournit la température et la pression absolue de référence. La densité du mélange déclaré à cet état convertit la valeur et l’écart-type en kg/s. L’EOS directe évalue la densité à la référence, y compris si le solveur hydraulique utilise une table.

À chaque évaluation, le noyau résout simultanément l’ajustement des paramètres sur tous les instants utilisables, avec un état stationnaire indépendant par instant. Pour la ligne \(i\), la prédiction \(h_i\), l’observation \(y_i\) et son écart-type \(\sigma_i\) s’expriment dans la même unité SI :

\[
r_i(z)=\frac{h_i(z)-y_i}{\sigma_i},\qquad
\Phi(z)=\tfrac12\sum_i r_i(z)^2.
\]

Le rapport présente, pour chaque grandeur, le nombre de mesures, le biais et la RMSE en Pa ou en kg/s, ainsi que la RMSE des résidus normalisés. L’objectif combine pressions et débits par \(\Phi\). Les statistiques dimensionnelles restent séparées.

## Sensibilités et arrêt

Pour un instant, les équations discrètes du noyau s’écrivent \(F(x,z)=0\), où \(x\) contient les pressions et débits normalisés et les inconnues des stations. Au point stationnaire convergé, la différentiation automatique évalue la dérivée de chaque loi de conduite par rapport au log de son paramètre. La même Jacobienne stationnaire clairsemée est factorisée une fois pour résoudre toutes les colonnes :

\[
F_x\,\frac{\partial x}{\partial z}=-F_z.
\]

Les dérivées des mesures incluent la reconstruction des débits après contraction, les conversions de mise à l’échelle et les écarts-types déclarés. Le pas de Levenberg–Marquardt utilise une SVD mince de cette Jacobienne des observations pondérées. Le gradient projeté contrôle la stationnarité sous les bornes. Le rapport d’un ajustement interrompu conserve le dernier point évalué et son diagnostic, lorsque disponible.

Les sensibilités décrivent les équations du mode hydraulique local. Un changement de mode peut entraîner une rupture de pente. Chaque instant nécessite une référence de pression physique. La calibration s’applique à des états stationnaires, isothermes, de composition homogène, avec les conditions et le mélange fournis par l’appelant. Une fermeture directe non idéale qui exigerait les dérivées caloriques d’une station en service ou d’une vanne Cv est refusée. Une table cohérente avec l’EOS directe permet d’évaluer les dérivées de son interpolant dans son domaine.

## Rang et intervalles

Le rang numérique compte les valeurs singulières de la Jacobienne pondérée supérieures à `ε_machine × max(nombre de mesures, nombre de paramètres) × s_max`. Le conditionnement `s_max/s_min` est publié quand toutes les directions sont identifiables. Un conditionnement élevé indique qu’une petite variation des mesures peut déplacer fortement certains paramètres. Au voisinage d’un optimum intérieur, si les erreurs sont indépendantes, centrées, approximativement gaussiennes, et de variances connues \(\sigma_i^2\), la linéarisation donne :

\[
\Sigma_z=V\,\operatorname{diag}(1/s_i^2)\,V^\top,\qquad
\Sigma_\theta=\operatorname{diag}(\theta)\,\Sigma_z\,\operatorname{diag}(\theta).
\]

Les variances sont fixées par la métrologie déclarée. La covariance physique suit l’ordre des paramètres et s’exprime dans les produits de leurs unités. Les intervalles marginaux à 95 % sont obtenus en exponentiant \(z_j\pm1{,}95996\sqrt{(\Sigma_z)_{jj}}\). Ils sont locaux et sensibles à la linéarisation, aux biais de mesure et aux erreurs de fermeture. Les cas de rang déficient, de borne active ou d’ajustement non convergé affichent un diagnostic et omettent les intervalles et la covariance. Le rapport les omet aussi si le calcul de l’incertitude dépasse les valeurs numériques représentables. [Quantiles de la loi normale, NIST/SEMATECH](https://www.itl.nist.gov/div898/handbook/eda/section3/eda3671.htm).

## Ajustement non abouti

Seul un ajustement de statut `completed` publie `estimates`. Pour `not_converged` et `ill_posed`, la réponse porte le statut, la raison, les avertissements et les lignes rejetées, mais aucun champ `estimates`. Si le calcul a produit un dernier itéré, il est publié sous le nom explicite `last_iterate` (même forme que `estimates`, sans intervalle), réservé au diagnostic : ce n'est jamais un résultat. Côté noyau, `CalibrationResult.estimates` est alors vide et `last_iterate` est renseigné.

## Validation

L’expérience jumelle utilise deux conduites en parallèle, trois états et six observations, avec un mélange méthane déclaré, l’EOS du gaz parfait, le frottement de Colebrook–White et un bruit fixé. Les écarts-types sont de 300 Pa et 0,05 kg/s. Les erreurs ajoutées en pression sont +40, −95 et +55 Pa et celles de débit +0,015, −0,024 et +0,009 kg/s. Les mesures comprennent des pressions relatives et un débit ramené à une référence explicite de 100 000 Pa et 288,15 K.

| Groupe | Rugosité vraie (m) | Estimation (m) | Intervalle marginal à 95 % (m) |
|---|---:|---:|---:|
| Conduite gauche | 0,00015000 | 0,00015004 | [0,00014834 à 0,00015176] |
| Conduite droite | 0,00070000 | 0,00069986 | [0,00069237 à 0,00070742] |

Le rang est 2 sur 2 et le conditionnement vaut 1,5594. Les RMSE dimensionnelles sont de 67,44 Pa et 0,01709 kg/s. Quatre lignes ajoutées au jeu sont refusées pour unité absente, instant inconnu, écart-type nul ou référence atmosphérique absente. La sentinelle rejouée avec une seule mesure donne un rang de 1 sur 2. Un essai analytique avec une conduite horizontale et deux régimes connus vérifie le rendement de 0,86 et le comportement sous une borne supérieure imposée à 0,80.

La cible Rust `calibration_l10` contient ces trois essais, dont le cas non abouti (aucune estimation publiée). Depuis la racine du dépôt, lancer `./scripts/validation.sh rapide` pour les inclure dans la suite rapide Docker de la CI.
