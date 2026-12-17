# GasLib-11, soutien de la pointe par CS02

Le [premier essai](pointe11.md) à pression variable a réduit le déficit
maximal aux sorties 02 et 03 de 3,30 à 0,265443 bar, sans franchir les
critères. Le minimum des deux sorties survient à 25 500 s. La marge de
pression à `entry02` ne vaut plus que 0,147255 bar à 24 900 s. La pression
d’aspiration de CS02 garde une marge minimale de 0,739903 bar à 29 100 s.
La commande de vitesse reste active aux 288 pas. Ces valeurs du témoin
motivent le choix du refoulement de CS02, commun aux deux sorties, en
conservant la commande amont.

## Une seule consigne supplémentaire

Le [test](../../../../../back/crates/gazflow-io/tests/support/pointe11.rs)
compare la pointe `pressure` de l’essai précédent à `pressure_speed`.
Les deux bras partent du même état à 60 bar et imposent 60 f bar absolus
à `entry01`. Le facteur f est celui des trois soutirages de la pointe B14.
La vitesse de CS01 reste à 4 100 tr/min. Dans le second bras, la vitesse
de CS02 suit 5 500 × [1 + 0,5 max(0, f − 1)] tr/min aux nœuds horaires,
avec interpolation linéaire. Son maximum à 6 h est 5 582,5 tr/min dans la
plage 3 500 à 6 500. La vitesse initiale de 5 500 tr/min est rétablie dès
12 h. La plus faible marge de pompage du témoin survient à 19 h 25 et
vaut seulement 626,36 J/kg. Une hausse permanente risquerait de la réduire.

Le coefficient 0,5 s’inspire de la relation de similitude H proportionnelle
au carré de la vitesse à débit réduit constant. Au premier ordre, il vise
un gain relatif de hauteur égal à la surcharge relative de demande. Le
calcul local ci-dessous examine cette hypothèse sur la carte réelle du
fichier `.cs`, sans supposer la similitude exacte de cette carte.

## Ordre de grandeur avant intégration

À l’aspiration, prenons 40,74 bar et 108,54 kg/s, ordre de grandeur des
deux soutirages de pointe et de 0,39 kg/s de combustible. Le point combine
des hypothèses locales et ne correspond pas à un échantillon simultané du
témoin. Avec χ = (101325 / 0,785) × 288,15 / 273,15 en J/kg, on trouve
Q = 108,54 χ / 4074000 = 3,627715 m³/s. Pour n en tr/min, la carte de
`T_CS2_M4_2` donne la hauteur adiabatique H en kJ/kg.

```text
H = 62,0918 − 0,0292953 n + 4,29877×10⁻⁶ n²
  + Q (−58,9579 + 0,0265692 n − 2,57876×10⁻⁶ n²)
  + Q² (4,32767 − 0,00240606 n + 2,45649×10⁻⁷ n²)
H_pompage = −49,8997 + 27,7343 Q − 0,0449561 Q²
```

D’après la [loi de station](../../../model/04-stations.md), avec e = 0,3 / 1,3,
la pression en bar à N05 est 40,74 (1 + 1000 e H / χ)^(1/e). Le calcul
de sortie en régime établi vaut √(p_N05² − K (52,499 × 1,03)²) avec le
même K que dans le premier essai.

| Vitesse, tr/min | H, kJ/kg | H_pompage − H, kJ/kg | N05, bar | Sortie, bar |
|---:|---:|---:|---:|---:|
| 5 500 | 44,846 | 5,275 | 55,960 | 39,647 |
| 5 582,5 | 46,101 | 4,020 | 56,442 | 40,323 |

Cette estimation garde l’aspiration fixe et néglige la variation du stock.
Elle sert à dimensionner une tentative unique. Le calcul du réseau complet
reste nécessaire pour vérifier les débits, la consommation de combustible,
l’aspiration, la puissance et le pompage pendant la montée et la descente.

## Décision et rejeu

Le test compare les calendriers complets après avoir annulé la seule
variation de vitesse de CS02. Il refuse un allégement de la demande et
l’absence de rampe. Les paramètres et contrôles de [P11](pointe11.md)
sont inchangés, dont les tolérances de résolution 10⁻¹⁰ et 10⁻¹² et le
bilan cumulé limité à 10⁻⁷ kg. Le candidat doit aussi conserver la loi
de consigne de CS02 à chaque pas accepté. Un basculement sur une limite
ne démontre pas l’effet recherché de la commande de vitesse.

Dans le conteneur backend limité de [B14](journee.md), exécuter la première
commande, puis la seconde à deux reprises dans des processus distincts.
Garder les statuts et deux fichiers stderr neufs, y compris si le test
signale un refus. Le test émet les deux lignes de calcul sur stderr.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::speed_support:: -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active pointe11::speed_support::peak_days -- --ignored --exact --nocapture --test-threads=1
```

Depuis la racine du dépôt, contrôler les deux passages. Le lecteur exige
que le témoin reproduise le calendrier et la trajectoire à l’origine du
diagnostic sur ce banc. Un changement de compilateur ou de configuration
qui affecte ces empreintes demande d’expliquer l’écart avant comparaison.

```sh
PYTHONPATH=docs/science/validation/transient/b14 python3 -B - "$JOURNAL" "$REJEU" <<'PY'
import json, sys
from check_active_day import reasons

def read(path):
    with open(path, encoding="utf-8") as log:
        rows = [json.loads(line.split("B14-P11B ", 1)[1])
                for line in log if "B14-P11B " in line]
    if [(r["size"], r["variant"], r["arm"]) for r in rows] != [
            (11, "peak", "pressure"), (11, "peak", "pressure_speed")]:
        raise ValueError("Paire incorrecte")
    control, trial = rows
    if (control["plan_sha256"] != "e2569e0898ddd23ca8b54b7d32c24af75ec95a254716b2871e50a1d7246e08c7"
            or control["trace_sha256"] != "e9028aff1d093068b0de16fef91806f9a820dfb06618a780c69e1711e0da6917"
            or control["plan_sha256"] == trial["plan_sha256"]):
        raise ValueError("Témoin non reproduit ou commande inchangée")
    for row in rows:
        if "stamp" in row and (row["stamp"]["boundaries_sha256"] != row["plan_sha256"]
                or row["stamp"]["network_sha256"] != control["stamp"]["network_sha256"]):
            raise ValueError("Empreintes incohérentes")
    return rows

rows = read(sys.argv[1])
if rows != read(sys.argv[2]):
    raise ValueError("Rejeu différent")
for row in rows:
    issues = reasons(row)
    if "balance" in row:
        steps = row["balance"]["accepted_steps"]
        station = row["balance"]["stations"].get("CS02_N04_N05", {})
        if not any(m["equation"] == "setpoint" and m["subject"] == "T_CS2_M4_2"
                   and m["active_steps"] == m["observed_steps"] == steps
                   for m in station.get("margins", [])):
            issues.append("Consigne CS02 non tenue")
    print(row["arm"], issues, row.get("residual_kg"), row.get("final_kg"))
    for name, margin in sorted(row.get("margins", {}).items()):
        if name.startswith(("entry", "exit", "N04/", "N05/")):
            print(name, margin)
    if row["arm"] == "pressure_speed" and issues:
        sys.exit(1)
PY
```

## Résultats sur la copie de travail

Deux exécutions optimisées reproduisent les mêmes enregistrements.
La trajectoire du témoin à pression seule conserve son empreinte et son
déficit de 26 544,303 Pa aux sorties 02 et 03 à 25 500 s. La commande de
vitesse adaptée conserve les mêmes réglages numériques et atteint 24 h
en 288 pas acceptés. Le lecteur ne relève aucun motif de refus. Le
défaut de masse cumulé vaut +6,9734 × 10⁻¹⁰ kg. La plus faible marge de
ces deux sorties est de +11 110,598 Pa à 25 200 s. À l’entrée 02, la
marge au plafond atteint son minimum de 18 864,806 Pa à 24 900 s.

L’empreinte SHA-256 des commandes du second bras est
`bffb3f7921eae4554b5167639e374fd2107e0325b3a1c08f7b553438911299c4`.
Celle de la trajectoire est
`a4cd0f10f2da6f3648a3db97c18b3c89b9de2d90f185b572b112a581c2610e4a`.
Ces empreintes décrivent le banc. Cette variante conserve sa propre
identité. Les refus de la pointe initiale et du soutien en pression seul
restent inscrits. Le banc ne compare pas les coûts à stock final imposé.
