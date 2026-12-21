# R03, rejouer la comparaison hydraulique B09 et B10

[Analyse de la reprise Euler et nouveau maillage](raffinement/README.md). Le refus de la série initiale est conservé.

Lire d'abord le [protocole figé](README.md). Le réseau est synthétique. La seule décision d'exploitation de ce témoin est le **refus pour pression aval insuffisante**. Une réussite informatique du banc signifie que la décision négative et les valeurs ont été correctement reproduites.

## Exécution

Employer une instance jetable sans authentification, un espace de données vide, le front et l'API d'une même révision, Chromium installé avec Playwright et Python 3.10 ou plus récent. La recette crée un réseau et modifie sa borne aval. Depuis la racine du projet, en adaptant les adresses et, si nécessaire, PLAYWRIGHT_MODULE au chemin du module Playwright installé, exécuter les commandes suivantes.

```sh
b=docs/science/validation/transient/r03-web
out=$(mktemp -d)
echo "$out"
python3 -B -m unittest discover -s "$b" -p 'test_*.py'
R03_DIR="$out/essais" GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  node scripts/test-r03-hydraulic.cjs > "$out/replay.log" 2>&1
python3 -B "$b/check.py" "$out/essais" "$out/replay.log" > "$out/result.json"
```

Conserver le code de retour de chaque commande, les empreintes des scripts, du binaire et du front, la révision, le journal et les 29 fichiers. La dernière commande seule suffit pour relire ces pièces. Code 0 si tous les contrôles sont satisfaits, 1 si une exigence échoue sur des pièces complètes, 2 si une pièce ou un champ manque. Dans tous les cas consulter `missing`, `studies.*.failures` et les marges. Un état incomplet ne doit jamais effacer les échecs mesurés.

Le pilote importe la géométrie par l'API puis ouvre la chronologie. Il règle la pression initiale à 30 bar, la durée à 8 s, le soutirage de `end` à zéro et la rampe côté `source` en bar absolus d'après contract.json. Il surveille `end`, ferme `gate` sur seuil bas, sans délai, retient cette étude comme référence puis abaisse seulement le seuil et calcule une variante sans fermeture. À chaque fois, il sélectionne l'infraction dans B10, télécharge la table au temps du minimum, examine la conduite sur la carte et compare les deux rapports. Chacune des six requêtes du navigateur est aussi rejouée par lot avec un identifiant distinct. Le pilote de ce23221 saisit le modèle et le solveur dans le champ JSON avancé. Il ne démontre ni l'édition intégrale sans JSON ni le rejeu par un autre utilisateur. L'option `GAZFLOW_R03_GUIDED=1` vise un front disposant de la saisie guidée et exige sa propre recette.

## Première série, ce23221

Les [critères R03 et F1](../../../../plans/plan-implementation-simone.md) demandent une dynamique vérifiée indépendamment. Les quatre régimes constants de la section 6, l'[onde libre](../b05/README.md) et la [fermeture sur onde initiale](../isolation-r03.md) restent des preuves distinctes. Le signal de six valeurs à la minute donne 150 s dans le seul contrôle d'interpolation. La présente expérience relie une pression aval calculée aux commandes et aux restitutions sur une même conduite.

Les essais web antérieurs de ce23221 contrôlaient notamment les journées de 23 h et 25 h et leurs intégrales signées de −414 000 et −450 000 kg. Pour la pression imposée qui atteint le seuil à 200 s, B09 indiquait 208,333 s et une action 50 s plus tard. B10 conservait un cas non résolu à 201,294 s et une marge de −70 166,679 Pa. Ces témoins sont conservés séparément de la rampe de 8 s.

Le premier lecteur avait supposé des pas tous égaux et un stock initial toujours publié. Il a renvoyé le code 2 sans exploiter les six séries. La relecture des mêmes fichiers garde les critères d'origine et le code 2 pour le stock initial manquant.

* Le service de ce23221 passe `None` à `TransientBalance::new` dans `gazflow-study/src/transient.rs`. La pression uniforme initiale de 3 MPa donne 15 079,644737 kg par l'EOS idéale. Cette estimation n'est jamais comptée comme une observation du stock initial. Une observation publiée doit couvrir exactement un état à l'instant zéro et respecter l'écart relatif de 10⁻¹¹.
* Le redémarrage après saut de commande commence à un demi-pas, puis `fit_interval` raccorde le dernier intervalle à 8 s. Le lecteur impose la grille nominale jusqu'à la commande, le demi-pas, le nombre total de pas, les bornes, le temps final et la présence de tous les états. Il examine chacun des 899 états des six trajectoires, y compris les reprises Euler. Aucune réduction déclarée. Pour la fermeture fine, deux dates après l'action tombent entre instants de référence. La pression de référence est interpolée linéairement entre points consécutifs de la grille à 512 cellules. Les écarts aux deux voisins restent contrôlés séparément et ne dépassent pas 5,040 Pa. Le débit nul et le stock conservé après action ne demandent aucune interpolation.
* Les six diagnostics d'équilibre sont positifs avec résidus initiaux nuls. Les six sorties par lot concordent avec les résultats archivés en flux. Les trois rapports comparatifs et les six extractions CSV donnent les mêmes valeurs contrôlées. La surveillance échantillonnée n'indique aucun intervalle non résolu. Chaque crochet commence à 6,625 s et contient le passage acoustique à 6,640625 s et le passage avec frottement à 6,640824 s. Aucune fermeture sur les seuils témoins.

Les écarts maximaux ci-dessous portent sur tous les états publiés, face à la méthode des caractéristiques avec frottement. Le débit est mesuré en amont et la pression en aval. Le minimum de pression survient à 8 s dans les six études.

| Mailles | Fermeture (s) | Écart P (Pa) | Écart q (kg/s) | Écart M (kg) | Passage de la baisse de 100 Pa (s) | Marge aval (Pa) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 6,75 | 18,9064 | 3,414 × 10⁻⁸ | 1,997 × 10⁻⁷ | 5,599434 | −318,758 |
| 64 | aucune | 4,8287 | 0,003868 | 0,0004963 | 5,599434 | −304,677 |
| 128 | 6,6875 | 11,3169 | 7,003 × 10⁻⁹ | 4,529 × 10⁻⁸ | 5,600094 | −311,168 |
| 128 | aucune | 3,0807 | 0,002456 | 0,0001994 | 5,600094 | −302,931 |
| 256 | 6,65625 | 5,7052 | 7,895 × 10⁻¹⁰ | 9,916 × 10⁻⁹ | 5,600106 | −305,556 |
| 256 | aucune | 1,9559 | 0,001555 | 0,0000799 | 5,600106 | −301,806 |

Le repère indépendant de 100 Pa est à 5,600106 s avec frottement. Le front analytique à 4 s n'est pas mesuré par ce repère. Le débit après isolation est nul, la dérive du stock reste inférieure à 2,01 × 10⁻¹¹ kg et le défaut de bilan relatif par pas à 3,39 × 10⁻¹⁵. Le cumul signé absolu est inférieur à 1,34 × 10⁻⁹ kg.

**Deux refus numériques subsistent.** Avec fermeture sur 64 mailles, l'erreur à 8 s vaut 18,758 Pa face à la limite acoustique et 18,906 Pa face à la référence dissipative, au-delà de 12,5 Pa. Aux instants communs, le maximum d'erreur de pression est à 6 s dans les deux séries. Il passe de 4,828675 à 3,080715 puis 1,955882 Pa. Les ratios 0,6380 et 0,6349 dépassent 0,6. Ni la grille grossière ni les raffinements ne peuvent être retirés. Une correction de la publication initiale ne suffirait donc pas à accepter cette campagne. Ce témoin court n'établit ni la conformité de TRR154, ni une journée complète avec stations, ni la qualification de F1.

Empreintes SHA-256 de la première campagne, à conserver avec les pièces.

| Pièce | Empreinte |
| --- | --- |
| Binaire de débogage | ade24ee646a670364a441ad7dae13268cb02445c528bc9536777f9b33d4d03bb |
| Ancien journal B09 et B10 | 817433263108ff260be28902f6bbb8dcbde7656f6dafb3828fc5d72d346dc3cc |
| Journal des six études | 086350595aee864c75f39fe360cab2ea6936dada840099936ec26f41b8744559 |
| Premier lecteur | 746431b3d3a411f1ed93ed3b2a8f6c85370aea098161a3ae45471ab3a6dc8a6a |
| Première sortie incomplète | 91d14a78eda2ba33ed6fd628fa7c83338c05ba47da9adc07b0bcd8634cb1dd01 |
| Relecture | 3fbe33c7aad70042b63a3693a1e16aa23aca0623ed95846941f40c3d6a0654cc |

## Saisie guidée et stock initial du 19 décembre 2026

Pour éprouver la saisie guidée, ajouter `GAZFLOW_R03_GUIDED=1` à
l’environnement de la commande navigateur ci-dessus. La nouvelle lecture
contrôle les six valeurs initiales et la couverture de leur bilan.
Le témoin donne 15 079,644737 kg à l’instant zéro. Les six bilans sont
complets à cet instant et conformes à la référence à 10⁻¹¹ près en
relatif. Les calendriers et les six décisions sont conservés.

Le lecteur rend le code 1. Le défaut de pression sur 64 mailles et les
rapports de raffinement restent hors tolérance. Ce constat est distinct
du code 2 obtenu avec la publication initiale incomplète. Les critères
et les équations de propagation sont inchangés.

Le SHA-256 du rapport de la copie de travail est
`f9c34b37dd0d5c1bbfc1991e50b01dfaaea0e93ba52864eeb5168e3e2ca23c8c`.
