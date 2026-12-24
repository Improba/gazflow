# Calibration stationnaire multi-instant

Le noyau v2 estime la rugosité absolue `ε` en mètres ou le rendement hydraulique `η` sans dimension sur des groupes de conduites nommées. Toutes les conduites du groupe partagent le paramètre. Le rendement agit sur le frottement selon `λ_eff = λ / η²`. L'appelant déclare les groupes, leurs bornes strictement positives et leurs valeurs initiales. L'optimisation utilise `z = ln(θ)` et conserve les bornes correspondantes en logarithme. Une conduite ne peut appartenir qu'à un groupe par type de paramètre.

Une même conduite peut porter un groupe de rugosité et un groupe de rendement. Le calage l'accepte mais émet un avertissement. Sur une conduite, `∂ ln λ_eff / ∂ ln η = −2` partout, tandis que `∂ ln λ / ∂ ln ε` ne varie que faiblement avec le nombre de Reynolds dans Colebrook–White. Seul le frottement effectif `λ/η²` est alors bien déterminé. Les deux valeurs calées ne sont pas identifiables séparément, même si le rang numérique est complet.

## Mesures et objectif

Chaque observation contient l’identifiant du nœud ou de l’organe, la grandeur, la valeur, l’unité, l’écart-type dans cette unité et un instant RFC 3339. L’instant doit coïncider exactement avec un état de conditions aux limites déclaré. Deux écritures avec des décalages horaires différents qui désignent le même instant sont équivalentes. Chaque ligne refusée conserve son numéro d’origine, son identifiant, son horodatage fourni et le motif. Les mesures admises restent traçables par ligne dans les résidus.

Les pressions sont exprimées en Pa ou en bar, avec une base absolue ou relative déclarée. Pour une pression relative, la pression atmosphérique absolue est obligatoire. Cette pression s’ajoute à la valeur convertie. L’écart-type subit seulement le changement d’unité. Le débit suit le sens de l’organe `from → to`. Une observation en m³/s normal fournit la température et la pression absolue de référence. La densité du mélange déclaré à cet état convertit la valeur et l’écart-type en kg/s. L’EOS directe évalue la densité à la référence, y compris si le solveur hydraulique utilise une table.

À chaque évaluation, le noyau résout simultanément l’ajustement des paramètres sur tous les instants utilisables, avec un état stationnaire indépendant par instant. Pour la ligne \(i\), la prédiction \(h_i\), l’observation \(y_i\) et son écart-type \(\sigma_i\) s’expriment dans la même unité SI :

\[
r_i(z)=\frac{h_i(z)-y_i}{\sigma_i},\qquad
\Phi(z)=\tfrac12\sum_i r_i(z)^2.
\]

Le rapport présente, pour chaque grandeur, le nombre de mesures, le biais et la RMSE en Pa ou en kg/s, ainsi que la RMSE des résidus normalisés. Le biais est la moyenne de « prédit − observé » : il est positif quand le modèle surestime la grandeur. L’objectif combine pressions et débits par \(\Phi\). Les statistiques dimensionnelles restent séparées.

Le rapport publie aussi le test global d’ajustement : \(\chi^2=\sum_i r_i^2=2\Phi\) au dernier point évalué, les degrés de liberté \(\nu=n-p\) (lignes admises moins groupes de paramètres) et la probabilité \(P(\chi^2_\nu>\chi^2)\), calculée par la fonction gamma incomplète régularisée (Press et coll., *Numerical Recipes*, § 6.2). Pour \(\nu=0\), la probabilité est omise. Sous \(p<0{,}01\), un avertissement indique que le modèle ou les écarts-types déclarés sont incompatibles avec les résidus. Les intervalles publiés sont alors probablement trop étroits d’un facteur proche de \(\sqrt{\chi^2/\nu}\) (facteur de Birge ; GUM, JCGM 100). Le noyau ne remet pas la covariance à l’échelle. Le test suppose des erreurs indépendantes et gaussiennes et un modèle presque linéaire au voisinage de l’optimum.

## Sensibilités et arrêt

Pour un instant, les équations discrètes du noyau s’écrivent \(F(x,z)=0\), où \(x\) contient les pressions et débits normalisés et les inconnues des stations. Au point stationnaire convergé, la différentiation automatique évalue la dérivée de chaque loi de conduite par rapport au log de son paramètre. La même Jacobienne stationnaire clairsemée est factorisée une fois pour résoudre toutes les colonnes :

\[
F_x\,\frac{\partial x}{\partial z}=-F_z.
\]

Les dérivées des mesures incluent la reconstruction des débits après contraction, les conversions de mise à l’échelle et les écarts-types déclarés. Le pas de Levenberg–Marquardt utilise une SVD mince de cette Jacobienne des observations pondérées. Le gradient projeté contrôle la stationnarité sous les bornes. Le rapport d’un ajustement interrompu conserve le dernier point évalué et son diagnostic, lorsque disponible.

Les sensibilités décrivent les équations du mode hydraulique local. Un changement de mode peut entraîner une rupture de pente. Chaque instant nécessite une référence de pression physique. La calibration s’applique à des états stationnaires, isothermes, de composition homogène, avec les conditions et le mélange fournis par l’appelant. Une fermeture directe non idéale qui exigerait les dérivées caloriques d’une station en service ou d’une vanne Cv est refusée. Une table cohérente avec l’EOS directe permet d’évaluer les dérivées de son interpolant dans son domaine.

## Rang et intervalles

Le rang numérique compte les valeurs singulières de la Jacobienne pondérée supérieures à `ε_machine × max(nombre de mesures, nombre de paramètres) × s_max`. Le conditionnement `s_max/s_min` est publié quand toutes les directions sont identifiables. Un conditionnement élevé indique qu’une petite variation des mesures peut déplacer fortement certains paramètres. Ce nombre dépend toutefois de l’échelle relative des colonnes. Le rapport publie donc aussi le conditionnement après normalisation de chaque colonne de la Jacobienne pondérée (`scaled_condition_number`). Au-delà de 30, un avertissement signale des paramètres presque colinéaires. Ce seuil est l’indice de conditionnement de Belsley, Kuh et Welsch (*Regression Diagnostics*, 1980, ch. 3), à partir duquel une quasi-dépendance est forte. Exemple de l’audit des études : une conduite de 0,6 m, `ε = 1,5 × 10⁻⁴ m`, deux régimes à Re = 5 × 10⁶ et 10⁷, une incertitude équivalente à 1 % sur `ln λ`, rugosité et rendement calés ensemble. Le conditionnement brut vaut 695, sous le seuil de 10³ souvent cité. Le conditionnement normalisé vaut 137. Les facteurs à 95 % atteignent ×117 sur `ε` et ×1,61 sur `η`. Au voisinage d’un optimum intérieur, si les erreurs sont indépendantes, centrées, approximativement gaussiennes, et de variances connues \(\sigma_i^2\), la linéarisation donne :

\[
\Sigma_z=V\,\operatorname{diag}(1/s_i^2)\,V^\top,\qquad
\Sigma_\theta=\operatorname{diag}(\theta)\,\Sigma_z\,\operatorname{diag}(\theta).
\]

Les variances sont fixées par la métrologie déclarée. La covariance physique suit l’ordre des paramètres et s’exprime dans les produits de leurs unités. Les intervalles marginaux à 95 % sont obtenus en exponentiant \(z_j\pm1{,}95996\sqrt{(\Sigma_z)_{jj}}\). Ils sont locaux et sensibles à la linéarisation, aux biais de mesure et aux erreurs de fermeture. Un intervalle qui dépasse les bornes déclarées du groupe est tronqué à ces bornes, avec un avertissement. La covariance publiée reste celle de la linéarisation, non tronquée. Les valeurs calées ne changent pas. Une troncature signale que la linéarisation ne décrit plus l’incertitude. Un intervalle par profil de vraisemblance (Bates et Watts, *Nonlinear Regression Analysis*, ch. 6) serait alors plus fidèle. Il n’est pas implémenté. Les cas de rang déficient, de borne active ou d’ajustement non convergé affichent un diagnostic et omettent les intervalles et la covariance. Le rapport les omet aussi si le calcul de l’incertitude dépasse les valeurs numériques représentables. [Quantiles de la loi normale, NIST/SEMATECH](https://www.itl.nist.gov/div898/handbook/eda/section3/eda3671.htm).

## Ajustement non abouti

Seul un ajustement de statut `completed` publie `estimates`. Pour `not_converged` et `ill_posed`, la réponse porte le statut, la raison, les avertissements et les lignes rejetées, mais aucun champ `estimates`. Si le calcul a produit un dernier itéré, il est publié sous le nom explicite `last_iterate` (même forme que `estimates`, sans intervalle), réservé au diagnostic : ce n'est jamais un résultat. Côté noyau, `CalibrationResult.estimates` est alors vide et `last_iterate` est renseigné.

## Validation

L’expérience jumelle utilise deux conduites en parallèle, trois états et six observations, avec un mélange méthane déclaré, l’EOS du gaz parfait, le frottement de Colebrook–White et un bruit fixé. Les écarts-types sont de 300 Pa et 0,05 kg/s. Les erreurs ajoutées en pression sont +40, −95 et +55 Pa et celles de débit +0,015, −0,024 et +0,009 kg/s. Les mesures comprennent des pressions relatives et un débit ramené à une référence explicite de 100 000 Pa et 288,15 K.

| Groupe | Rugosité vraie (m) | Estimation (m) | Intervalle marginal à 95 % (m) |
|---|---:|---:|---:|
| Conduite gauche | 0,00015000 | 0,00015004 | [0,00014834 à 0,00015176] |
| Conduite droite | 0,00070000 | 0,00069986 | [0,00069237 à 0,00070742] |

Le rang est 2 sur 2 et le conditionnement vaut 1,5594. Le test global donne \(\chi^2=0{,}502\) pour 4 degrés de liberté, soit \(p=0{,}973\), sans avertissement. Avec des écarts-types déclarés dix fois trop petits, les estimations restent identiques, \(\chi^2\) vaut 50,2 et \(p=3{,}3\times10^{-10}\). Le rapport émet alors l’avertissement. Les RMSE dimensionnelles sont de 67,44 Pa et 0,01709 kg/s. Quatre lignes ajoutées au jeu sont refusées pour unité absente, instant inconnu, écart-type nul ou référence atmosphérique absente. La sentinelle rejouée avec une seule mesure donne un rang de 1 sur 2. Un essai analytique avec une conduite horizontale et deux régimes connus vérifie le rendement de 0,86 et le comportement sous une borne supérieure imposée à 0,80.

Le cas de l’audit, rugosité et rendement sur la même conduite, reproduit un conditionnement brut de 694,6 et normalisé de 137,0, puis les trois avertissements : conduite doublement paramétrée, quasi-colinéarité et intervalles tronqués aux bornes. Les deux valeurs calées restent égales aux valeurs vraies.

La cible Rust `calibration_l10` contient ces quatre essais, dont le cas non abouti (aucune estimation publiée). Les champs `scaled_condition_number`, `chi_square`, `degrees_of_freedom` et `chi_square_p_value` existent dans `CalibrationResult` du noyau. La réponse de l’API v2 ne les reprend pas encore. Depuis la racine du dépôt, lancer `./scripts/validation.sh rapide` pour les inclure dans la suite rapide Docker de la CI.
