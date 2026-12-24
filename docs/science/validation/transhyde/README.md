# Hydrogène, pression et stock sur les scénarios TransHyDE

**Deux vérifications locales, deux jeux d’entrées différents.** La première
masque une pression et impose le débit. La seconde fournit les pressions
et températures pour examiner le seul inventaire de gaz. Les deux utilisent
des résultats publiés de SIMONE, sans accès au logiciel. Les scénarios
ne fournissent ni la géométrie complète ni un temps de calcul comparable.
Ces contrôles exploratoires ne qualifient ni R08 ni R18.

[Kuzyaka et al., Next Energy 12, 100629, 2026](https://doi.org/10.1016/j.nxener.2026.100629).
Les couvertures des [annexes A](https://ars.els-cdn.com/content/image/1-s2.0-S2949821X26001195-mmc1.xlsx)
[et B](https://ars.els-cdn.com/content/image/1-s2.0-S2949821X26001195-mmc2.xlsx)
identifient les cinq scénarios. Dans B, les feuilles Case_1 à Case_5
donnent l’objet, la grandeur, la valeur, l’unité et l’outil. Le [lecteur](lecture.py)
et les [contrôles des sources](comparaison.py) vérifient les empreintes des
classeurs, les unités et les deux extrémités de chaque conduite par
rapprochement avec les pressions et les chutes publiées. Les pressions en
barg sont converties en Pa absolus avec une atmosphère supposée de 1,01325 bar.

## Pression du second nœud

La [préparation](pression.py) utilise le cas 3 pour déterminer une résistance
par conduite. Le [calcul Rust](../../../../back/crates/gazflow-core/examples/transhyde_pressure.rs)
appelle `PipeCell::residual` sur une conduite horizontale isotherme à 283,15 K.
Les deux scénarios déclarent Nikuradze. Dans la [loi de quantité de mouvement](../../model/02-pipe.md),
on suppose un frottement constant. Le banc fixe le facteur de Darcy à 0,01,
le diamètre à 1 m et utilise une longueur équivalente comme seul paramètre
d’ajustement. La perte signée est proportionnelle à `L · |ṁ| · ṁ`.
Le facteur commun de 1/100 appliqué aux débits énergétiques s’annule
entre l’étalonnage et la prévision. Cette variable
interne ne constitue pas une conversion physique des MW en kg/s.

Dans le cas 2, le programme reçoit le débit signé et la première pression,
puis cherche la seconde entre 1 et 150 bar absolus par dichotomie. La
pression cible reste hors du programme Rust. Le second nœud peut être en
amont. Les entrées ont déjà servi au contrôle de stock. Le test reste
rétrospectif. [Rapport](comparaison-pression.json) · [Contre-vérification](controle_pression.py)

<!-- chiffres:pression -->
| Calcul | Conduites | Médiane (Pa) | 95e centile (Pa) | Maximum (Pa) |
|---|---:|---:|---:|---:|
| Toutes les conduites retenues, GazFlow | 826 | 0,202 | 1,686 | 908,464 |
| Toutes les conduites retenues, Chute conservée | 826 | 2054,405 | 65569,687 | 1791383,553 |
| Variation du débit ≥ 10 %, GazFlow | 431 | 0,209 | 2,696 | 908,464 |
| Variation du débit ≥ 10 %, Chute conservée | 431 | 3238,678 | 84310,150 | 1791383,553 |

Sur 1691 conduites, 865 sont écartées avant résolution. Toutes les résolutions retenues aboutissent. Le débit change de sens sur 82 conduites.
<!-- fin:pression -->

Les seuils d’identification et le décompte des exclusions figurent dans le
[protocole](protocole.md). Sur 619 conduites, l’écart ne dépasse pas un pas
de représentation de la pression cible en simple précision. La médiane
est à l’échelle de l’arrondi du fichier. Ces observations ne mesurent
pas l’exactitude physique d’un capteur ou du réseau.

## Stock à deux demi-volumes

Le [premier essai](resultats.json) emploie la pression représentative des
propriétés stationnaires. L’[essai suivant](ports.py), décidé après lecture
des résultats, appelle [le calcul de stock de GazFlow](../../../../back/crates/gazflow-core/examples/transhyde_stock.rs)
sur une maille de 1 m³. Les deux densités sont évaluées séparément aux
extrémités et passées à [PipeHistory::linepack_kg](../../../../back/crates/gazflow-core/src/transient/pipe.rs).
Cette expérience impose les températures publiées. Elle ne simule pas le
profil thermique dans la conduite.

Pour chaque conduite, le stock calculé est le stock SIMONE du cas de
référence multiplié par le rapport des masses de la maille entre scénario
et référence. Ce rapport suppose un volume et une base normale inchangés.
Le stock cible intervient uniquement dans la notation. Les résultats
portent sur les variations relatives. Les maxima absolus et relatifs
peuvent concerner des conduites différentes.

<!-- chiffres:stock -->
| Loi et cas de référence | Cas évalué | Conduites | Maximum relatif (%) | Maximum absolu (Nm³) |
|---|---:|---:|---:|---:|
| GERG-2008, cas 3 | 2 | 1691 | 0,00003438 | 0,4743 |
| GERG-2008, cas 3 | 5 | 1691 | 0,00027526 | 0,8148 |
| Papay, cas 1 | 4 | 1691 | 55,55555169 | 98695,4418 |
<!-- fin:stock -->

[Rapport GERG](comparaison-ports.json) · [Rapport Papay](comparaison-papay.json) ·
[Contrôle indépendant GERG](controle_ports.py) · [Constantes critiques Papay](https://coolprop.org/fluid_properties/fluids/Hydrogen.html)

* **Influence de la température.** En imposant 10 °C partout, l’écart du
  tronçon CS14-CSO^CS14-CVO atteint 14,24 % dans le cas 2. SIMONE indique
  106,85 °C à une extrémité et 10 °C à l’autre. Avec ces deux températures,
  l’écart passe sous 0,00001 Nm³.
* **Écart conservé entre 2030 et 2045.** Sur X-0600^TPP-0100, les lignes
  31726 à 31730 du cas 1 et 21633 à 21637 du cas 4 suggèrent un changement
  de section. Le [diagnostic](section.py) compare le débit énergétique
  divisé par la vitesse, le pouvoir calorifique et la masse volumique,
  à conversion constante. Il trouve un rapport de sections de 2,25 sans
  utiliser les stocks. C’est le seul écart à l’unité supérieur à 1 % sur
  les 1 450 tronçons avec au moins 1 MW et 0,01 m/s en valeur absolue
  dans les deux cas. Un diamètre multiplié par 1,5 à longueur constante
  est compatible avec ces [indices](section.json). La géométrie réelle
  reste à vérifier. Le résultat Papay conserve cette conduite.

## Rejeu

Les rapports proviennent du noyau `fe2a512`. Vérifier une nouvelle version
depuis la racine du dépôt avec l’image backend préparée, le [quota partagé](../../../testing/cpu-budget.md)
et les deux fichiers XLSX de l’éditeur dans `docs/temp/transhyde` (dossier ignoré par git, absent d’un clone neuf : ces fichiers sont à fournir par l’utilisateur), sous leurs
noms d’origine. Le [script](rejouer.sh) crée un sous-dossier neuf, compile
les exemples de la copie courante et les exécute deux fois. Il compare
les sorties entre répétitions, effectue les contrôles indépendants et
compare les cinq rapports aux fichiers versionnés. Un changement de
plateforme peut modifier les derniers chiffres. Examiner toute différence
avant de modifier une référence.

```bash
python3 -B scripts/cpu/budget.py --threads 1 -- bash /app/docs/science/validation/transhyde/rejouer.sh /app/docs/temp/transhyde
```
