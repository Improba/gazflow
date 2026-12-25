# GazFlow sur 582 nœuds · Quelle part de l’écart vient de la somme des débits ?

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Sur le profil B, la pointe de demande passe de 6 h à 9 h. Le régulateur 6
s’ouvre, puis reprend sa consigne. Les deux pas de changement de mode
contribuent ensemble pour 0,76 µg aux 100,73 µg de défaut initial du
maintien. La réduction des débits aux frontières explique à elle seule
environ 1,02 µg d’écart avec le bilan indépendant.

[Critère avant rejeu](critere.txt) · [Décomposition des quatre journées](decomposition.json)
· [Comparaison des deux moteurs](comparaison.json) · [Expérience initiale](../replan50/README.md)

## 1. Séparer conduites, nœuds et arithmétique

Les débits sont positifs vers l’intérieur du réseau aux injections et
orientés de l’entrée vers la sortie dans chaque conduite. Pour chaque pas
Euler accepté de durée Δt, on note

- ΔM la variation de stock, calculée conduite par conduite à partir des
  différences de masse volumique aux deux bouts, multipliées par le
  demi-volume géométrique de la conduite à une maille,
- P la somme des débits entrants moins sortants aux ports des conduites,
  multipliée par Δt,
- E la somme des injections nodales moins la consommation de combustible,
  multipliée par Δt.

Le [lecteur](decomposer.py) part des valeurs binaires publiées, utilise
62 chiffres significatifs en décimal et lit les longueurs et diamètres
dans le XML. Il reconstitue la durée à partir des dates du journal.
Les pas raccourcis peuvent perdre quelques bits dans cette soustraction.
L’identité ΔM − E = (ΔM − P) + (P − E) sépare les contributions des
conduites et des nœuds. Elle ne localise pas à elle seule la cause des résidus
de chaque équation. Les heures de regroupement sont celles des fins de pas.
Les projections avec `math.fsum` sont des diagnostics arithmétiques.

| Cumul J2 en µg | ΔM − P | P − E | ΔM − E | Ancien moteur | Somme compensée |
|---|---:|---:|---:|---:|---:|
| A, maintien | 83,326 | −1,281 | 82,045 | 83,016 | 82,045 |
| A, hausse | 98,420 | −1,450 | 96,969 | 97,941 | 96,970 |
| B, maintien | 100,733 | −1,030 | 99,702 | 100,727 | 99,697 |
| B, hausse | 99,755 | −1,282 | 98,473 | 99,518 | 98,468 |

Sur le maintien B, les deux principales contributions dans les conduites
sont celles de `pipe_278` et `pipe_275`, respectivement +35,63 et
+24,13 µg. Le cumul ΔM − P dépasse à lui seul 100 µg. Le seuil du
protocole porte sur le défaut global. Passer sous ce seuil ne garantit
pas que chaque composante ait diminué.

## 2. Vérifier ce qui change dans le moteur

Le [calcul des échanges](../../../../../back/crates/gazflow-core/src/transient/study.rs)
étend la somme compensée de Neumaier aux demandes de continuité proches
de l’arrondi. La tolérance de continuité vaut ici 10⁻¹⁴ et la tolérance
relative 2 × 10⁻¹³. La politique de [Newton](../newton50/README.md), les
équations et les critères de convergence sont inchangés. Pour les deux
tolérances par défaut, le chemin antérieur reste actif. La variation de
stock reste calculée séparément. La correction est postérieure à la
résolution hydraulique et ne cherche pas à minimiser ΔM − E en imposant
la valeur d’un des deux termes.

La base `be49148` reproduit les 2 308 pas de la campagne précédente.
Le [comparateur](comparer.py) vérifie que les entrées, les états, les
débits, la consommation de la station, les modes, les horloges et le
rapport final, rejets compris, restent identiques. Il traite séparément
les échanges, le défaut de chaque pas et son cumul. Les temps de calcul
et le pic mémoire sont exclus de la comparaison d’identité. Les deux
moteurs redémarrent du même état archivé à minuit, cumul antérieur inclus.

Le critère fixé avant le rejeu compare la somme sur J2 des valeurs
absolues des écarts entre la masse nette publiée à chaque pas et E, en µg.
La colonne de droite donne le rapport des deux sommes avant arrondi.

| Réalisation | Avant (µg) | Après (µg) | Facteur de réduction |
|---|---:|---:|---:|
| A, maintien | 2,02202 | 0,00030 | 6814 |
| A, hausse | 2,02202 | 0,00027 | 7595 |
| B, maintien | 2,03398 | 0,02258 | 90 |
| B, hausse | 2,04986 | 0,03757 | 55 |

Les quatre sommes diminuent. Le supplément d’erreur sur B inclut
l’incertitude de reconstruction des durées. La somme signée des défauts
par pas et la différence des cumuls aux deux extrémités de J2 restent
toutes deux sous 100 µg avec la compensation. La marge de 0,30 µg
pour le maintien B est faible. Elle ne constitue pas une estimation
de l’incertitude de mesure ni de l’erreur de discrétisation.

**Le profil B reste refusé pour le classement économique.** Les 578 pas
acceptés après deux tentatives rejetées ne restaurent pas les 576 dates
à 150 s. Le contrôle porte sur les quatre réalisations simulées de J2.
La première journée et les choix prévisionnels sont repris des archives.
Ce rejeu n’est ni une mesure terrain, ni une nouvelle validation du
programme complet, ni une comparaison avec SIMONE.

## 3. Reproduire

Les [tests rapides](test_bilan.py) utilisent les résultats inclus.

```sh
python3 -B -m unittest -v test_bilan.py
```

Pour le rejeu long, suivre la [construction de la référence à 150 s](../replan50/reproduction.md).
Conserver le même stationnaire `/steady` et la même archive de minuit
`/actual` pour les quatre configurations. Dans deux copies séparées,
celle de `be49148` et la version de cette expérience, ajouter les exemples
`replan50.rs` et `replan50b.rs` à partir des correctifs du dossier précédent.
Conserver le code de production de chaque version. Dans chaque conteneur
backend avec deux fils Rayon, depuis `back/`, monter le dossier de sortie
propre à la version sous `/sortie`.

```sh
set -eu
cargo build --offline --locked --release -p gazflow-io --example replan50 --example replan50b
for cas in a b
do
  mkdir -p "/sortie/$cas"
  exe=target/release/examples/replan50
  if test "$cas" = b; then exe=target/release/examples/replan50b; fi
  "$exe" /steady actual_hold /actual > "/sortie/$cas/actual_hold.jsonl" &
  maintien=$!
  "$exe" /steady actual_quarter /actual > "/sortie/$cas/actual_quarter.jsonl"
  wait "$maintien"
done
```

Monter ensuite les deux sorties sous `/ref` et `/new`. Les empreintes
de pas de la base doivent correspondre à celles de `replan50`. Les
durées de la comparaison varient selon le poste et la charge.

```sh
set -eu
p=/app/docs/science/validation/planning/bilan52
python3 -B "$p/decomposer.py" dat/GasLib-582-v2-20211129.net "$p/../replan50" /ref/a /ref/b > /tmp/decomposition.json
python3 -B "$p/comparer.py" /ref /new > /tmp/comparaison.json
```

## 4. Le résultat tient-il sur 4 197 nœuds ?

La [journée ajustée de la nomination 1590](../../transient/c05/nomination50/README.md#précision-et-reconstitution-du-stock)
utilise les mêmes tolérances. Le [contrôle](grand_reseau.py) compare les
324 états observés dans les deux relevés, à programme et état initial
identiques. Hors échanges et erreurs de bilan, toutes les colonnes publiées
sont identiques. Les 23 tentatives rejetées et les 671 étages sont conservés.
Ce contrôle ne porte pas sur les champs internes absents du relevé.

| Mesure sur 24 h | Référence | Rejeu compensé |
|---|---:|---:|
| Défaut interne final (µg) | −1,008 | −1,782 |
| Défaut final recalculé depuis le stock (µg) | +0,831 | −0,092 |
| Maximum absolu recalculé aux fins de pas (µg) | 8,644 | 8,382 |
| Intégration avec deux fils Rayon (s) | 185,35 | 196,04 |

La valeur absolue du défaut interne final **augmente** sur ce cas.
Les deux calculs passent le seuil de 100 µg. Le réseau retrouve le stock
à 1,4 mg près et respecte les pressions d’étude. Il enfreint toujours
38 maxima et un minimum d’origine à chaque fin de pas. Les [durées](grand_reseau.json)
sont des observations individuelles, hors recherche de consigne et préparation,
à charge non contrôlée. On ne peut pas attribuer leur différence à la sommation.

Reprendre la [procédure du grand réseau](../../transient/c05/nomination50/README.md#reproduction-du-calcul)
sur le moteur d’origine. Conserver `strict.json`, `ajustement.json`
et `adjusted.json` sous `/avant`. Sur le nouveau moteur, réutiliser exactement
la même commande `jour-strict` du dernier calcul, le même réseau et le même
état de départ. Écrire uniquement le nouveau `adjusted.json` sous `/apres`.

```sh
python3 -B /app/docs/science/validation/planning/bilan52/grand_reseau.py /avant /apres
```
