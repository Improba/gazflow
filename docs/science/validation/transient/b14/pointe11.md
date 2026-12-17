# GasLib-11, sensibilité de la pointe et de l’indisponibilité à la pression d’entrée

Le [test](../../../../../back/crates/gazflow-io/tests/support/pointe11.rs)
utilise le [cas de service](../../stations/service.md) synthétique de la
[journée B14](journee.md). La nomination du fichier `.scn` est distincte.
Les trois sorties imposent 30,675, 52,499 et 52,499 kg/s de soutirage
multipliés par le même facteur horaire f. Les injections imposées à
`entry02` et `entry03` restent à 23,288 et 87,373 kg/s. Seul le débit à
`entry01` équilibre les autres flux, le combustible et la variation du stock.

## Condition nécessaire au départ

Les conduites horizontales de 55 km ont un diamètre de 0,5 m, une rugosité
de 0,1 mm et une section A. En régime stationnaire turbulent, pour le gaz
idéal isotherme du banc et la loi de Nikuradse, la perte en carré de
pression absolue vaut K q |q| avec q en kg/s et p en bar.

```text
λ = [−2 log10(0,0001 / (3,7 × 0,5))]⁻²
K = λ (55000 / 0,5) (101325 / 0,785) (288,15 / 273,15) / (10⁵ A)²
  = 0,53340495598847 bar² / (kg/s)²
```

La vanne ouverte égalise N01 et N03. Posons a le soutirage d’exit01 et
d la somme des deux autres. Négligeons d’abord le combustible de CS02,
prélevé à N05. Le débit x de N02 vers N04 et le débit y de N03 vers N04
vérifient alors x + y = d et (a + x)² + x² = y². Les deux débits sont
positifs ici. La racine x = √(2 d (a + d)) − (a + d) est unique par
monotonie des pertes signées. Ajouter le combustible revient à augmenter
d. Le débit y = a + 2 d − √(2 d (a + d)) croît pour d ≥ a, ainsi que le
complément u = a + d − 23,288 − 87,373 fourni par l’entrée à pression
imposée. L’omission du combustible rend donc les bornes optimistes.

* Avec CS01 en dérivation libre, N01 et `entry03` ont même pression.
  Le minimum à N04 vaut 40 bar. Il faut donc à `entry01` au moins
  √(40² + K (y² + u²)).
* Même avec CS01 active, la limite de 70 bar à `entry02` borne la pression
  de N04 par √(70² − K (23,288² + y²)). Les deux dernières conduites
  imposent à N05 au moins √(40² + K (52,499 f)²).

| f | Minimum à entry01 si CS01 dérivée, bar | Maximum à N04, bar | Minimum à N05, bar |
|---|---:|---:|---:|
| 1 | 68,480452 | 43,067898 | 55,408857 |
| 1,01 | 69,153084 | 42,419934 | 55,674871 |
| 1,03 | 70,532594 | 41,073241 | 56,210969 |

À l’initialisation de l’indisponibilité, les 60 bar de la journée initiale
sont incompatibles avec les bornes. La non-convergence seule ne le démontrait
pas. En pointe à +3 %, l’hypothèse supplémentaire d’une dérivation de CS01
serait incompatible avec le plafond de 70 bar en stationnaire. Dans la
pointe B14, CS01 reste active. Le rapport minimal de CS02 serait alors
d’environ 1,369 en stationnaire. Ces calculs ne tranchent ni la capacité
des machines ni la tenue de la pointe transitoire, pendant laquelle les
conduites peuvent restituer du gaz.

## Essai fixé avant intégration

Le bras `fixed` conserve les commandes B14 à 60 bar. Le bras `support`
change uniquement la pression absolue de `entry01` aux 25 nœuds horaires.

| Cas | Loi, bar | Minimum à 18 h, bar | Maximum à 6 h, bar |
|---|---:|---:|---:|
| Pointe, CS01 et CS02 actives | 60 f | 59,4 | 61,8 |
| CS01 dérivée, CS02 active | 69,25 f | 68,5575 | 69,9425 |

En dérivation, viser 41 bar à l’aspiration de CS02 au départ avec sa
consommation indicative de service de 0,389242 kg/s donne 69,269 bar à
`entry01` par la première formule, arrondis au quart de bar. Le moteur
recalcule le combustible. La dépendance en f s’inspire de l’homogénéité
des pertes quadratiques. Elle reste une hypothèse puisque deux injections
sont fixes et que le stock et les machines varient. Il n’y a ni écrêtage
ni recalage en cours de journée.

Le test compare les calendriers sérialisés en rétablissant la seule
pression d’ancrage à 60 bar. Il refuse aussi un allégement artificiel
du débit de sortie. Même réseau, mêmes contraintes, mêmes modes et
vitesses, mêmes retraits, mêmes interpolations et mêmes règles B14 dans
les deux bras. Les résolutions utilisent toutes deux 10⁻¹⁰ en relatif
et 10⁻¹² en continuité. Le témoin diffère donc du calcul initial par sa
précision relative. Le seuil de bilan cumulé reste à 10⁻⁷ kg. L’essai
conserve les profils gelés en lecture seule. La réussite du soutien
qualifierait seulement une nouvelle commande à demande inchangée.

## Rejeu et lecture

Dans le conteneur backend limité de la [recette B14](journee.md), exécuter
la première commande puis la seconde deux fois à froid. Conserver les
statuts et les deux journaux complets, même après refus.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active pointe11:: -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::pressure_only_days -- --ignored --exact --nocapture --test-threads=1
```

Depuis la racine, comparer les lignes entières et appliquer le lecteur
B14 à chaque bras. Les marges indiquent le minimum signé en Pa ou kg/s
et son instant en secondes, état initial inclus. Les commandes prescrites
identiques ne suffisent pas à établir le service en cas d’arrêt. Un écart
de stock interdit d’interpréter un changement de consommation comme une
économie à service et stock identiques.

```sh
PYTHONPATH=docs/science/validation/transient/b14 python3 -B - "$JOURNAL" "$REJEU" <<'PY'
import json, sys
from check_active_day import reasons

def read(path):
    with open(path, encoding="utf-8") as log:
        rows = [json.loads(line.split("B14-P11 ", 1)[1])
                for line in log if "B14-P11 " in line]
    keys = [(v, a) for v in ("peak", "outage") for a in ("fixed", "support")]
    if [(r["variant"], r["arm"]) for r in rows] != keys:
        raise ValueError("Matrice absente, incomplète ou dupliquée")
    if len({r["plan_sha256"] for r in rows}) != 4:
        raise ValueError("Calendriers dupliqués")
    for row in rows:
        if "stamp" in row and row["stamp"]["boundaries_sha256"] != row["plan_sha256"]:
            raise ValueError("Empreinte de calendrier incohérente")
    return rows

rows = read(sys.argv[1])
if rows != read(sys.argv[2]):
    raise ValueError("Rejeu différent")
failed = False
for row in rows:
    issues = reasons(row)
    print(row["variant"], row["arm"], issues, row.get("residual_kg"))
    for name, margin in sorted(row.get("margins", {}).items()):
        if name.startswith(("entry", "exit", "N04/", "N05/")):
            print(name, margin)
    if row["arm"] == "support" and issues:
        failed = True
sys.exit(int(failed))
PY
```

Les refus de `fixed` sont conservés comme témoins. Une conclusion positive
sur les deux soutiens exige la réussite des tests, du rejeu et du lecteur
pour ces deux bras. Le résultat ne remplace aucune ligne de la matrice B14.
