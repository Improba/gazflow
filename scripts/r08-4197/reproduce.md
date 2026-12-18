# R08 · Rejeu indépendant sans sonde de Newton

Deux contrôles répondent à des questions distinctes.

- Les [lecteurs historiques](radial.md#reproduction) vérifient la chaîne d’archives et exigent les empreintes des témoins, dont le journal E instrumenté. Les valeurs d’itération au départ 28 et la stagnation de Newton relèvent uniquement de cette preuve.
- Le [lecteur de rejeu](reproduce.py) exige explicitement `--fresh`. Il contrôle une nouvelle campagne A à G sur les mêmes XML, le même réseau, les mêmes commandes et les mêmes critères physiques. Il refuse toute trace de sonde. Il indique `archived_logs_verified=false` et `newton_diagnostics="not_measured"`, y compris si un refus du solveur mentionne les mêmes objets.

Le mode de rejeu n’exige aucun journal préexistant. Les seuls fichiers externes en entrée sont les trois fichiers GasLib cités dans la [fiche A/B](README.md). Utiliser un dossier neuf hors dépôt. Chaque paire `.log` et `.status` conserve les deux flux réunis et le code du processus Rust. Un refus numérique explicite reste distinct d’une erreur de compilation ou d’un test interrompu.

## Exécution

Depuis la racine du dépôt, définir `DAT` sur le corpus réel monté par le service backend. Le répertoire de sortie doit avoir un chemin absolu accessible à Docker. Les six commandes suivantes exécutent seulement des études stationnaires. La commande E enchaîne E17, E62 et E120.

```bash
set -eu
a=scripts/r08-4197
OUT=$(mktemp -d)
printf '%s\n' "$OUT"
run_sector() {
    local key=$1 target=$2 rc=0
    shift 2
    docker compose run --rm --no-deps -T "${mounts[@]}" back \
        cargo test --locked --release -p gazflow-io --test "$target" "$@" \
        > "$OUT/$key.log" 2>&1 || rc=$?
    printf '%s\n' "$rc" > "$OUT/$key.status"
    return "$rc"
}
mounts=()
run_sector r08 r08_4197 -- --ignored --test-threads=1 --nocapture
python3 -B "$a/read.py" "$DAT" "$OUT/r08.log" > "$OUT/ab.json"
run_sector c r08_4197_group c_group -- --ignored --exact --nocapture
digest=$(sha256sum "$OUT/r08.log" | cut -d' ' -f1)
warm=(-v "$OUT/r08.log:/evidence/r08.log:ro" -e "R08_FRESH_AB_SHA256=$digest")
mounts=("${warm[@]}")
run_sector d r08_4197_restart d_from_b -- --ignored --exact --nocapture
mounts=()
run_sector e r08_4197_isolated isolated_additions -- --ignored --exact --nocapture
mounts=("${warm[@]}")
run_sector f r08_4197_scaled f120_local_guess -- --ignored --exact --nocapture
run_sector g r08_4197_radial g_radial_sectors -- --ignored --exact --nocapture
python3 -B "$a/reproduce.py" --fresh "$DAT" "$OUT" > "$OUT/replay.json"
```

D, F et G vérifient le SHA-256 des octets du nouveau journal A/B monté en lecture seule et déclarent `fresh_ab=true`. Sans la variable `R08_FRESH_AB_SHA256`, ces tests exigent toujours l’empreinte A/B d’origine. Le lecteur de rejeu recalcule l’empreinte A/B et les deux amorces adaptées de F et G. Une modification de ce journal après calcul invalide la chaîne.

## Lecture du verdict

Le rapport conserve séparément les refus du solveur et les résultats des résolutions abouties. Il vérifie les bilans, les nominations, la référence imposée, les îlots, les modes et les marges. Pour G, il reconstruit les douze secteurs et leurs intervalles depuis les XML, puis compare les identifiants des 28 nœuds et 62 conduites attendus. Les sorties `effect` décrivent le résultat de chaque essai. `matches_outcome` indique si ce résultat correspond au verdict observé lors de la campagne initiale.

La série de référence inclut les refus explicites de C, D et E120 sur le 28 et `sink_178`, le changement d’ancrage de l’îlot 83 en E17 et les effets locaux validés en E62, F120 et G. Le code 0 exige la reproduction de ces verdicts et de l’effet A/B. Un verdict différent rend le code 2 et reste visible dans le rapport. Le code 1 signale une preuve absente, invalide ou incompatible. `radial_effect` donne séparément le résultat de G. La faisabilité globale reste hors du périmètre.

Pour les contre-tests avec les six journaux neufs, lancer `python3 -B scripts/r08-4197/test_reproduce.py "$DAT" "$OUT"`. Les fichiers publiés et l’attribution de GasLib sont référencés dans la [fiche A/B](README.md). Conserver le corpus, les journaux et les rapports de calcul hors dépôt.

## Rejeu sans sonde du 18 décembre 2026

Les six processus ont rendu 0. Le lecteur a reproduit les neuf verdicts A, B, C, D, E17, E62, E120, F120 et G. Les trois refus du solveur et le changement de référence de E17 sont conservés. Le contrôle des six états convergés retrouve les mêmes valeurs numériques dans les tables de pressions, débits, injections, densités, modes et pressions intérieures que dans la campagne initiale. G laisse 669 nœuds et 1 967 conduites hors limites.

La comparaison complémentaire a classé les entrées de chaque champ par identifiant après décodage JSON. Les enregistrements de fin, y compris les refus, coïncident également. Les journaux complets diffèrent. La nouvelle campagne ne mesure aucun état interne de Newton. Les trois contre-tests du lecteur sont passés.

| Élément | SHA-256 du rejeu |
| --- | --- |
| Lecteur `reproduce.py` | `ca91d3269b72995545f6f053eda336fa3a3a1fc0e8e76d89fb8e3b2eac1c1831` |
| `r08.log` | `2911ec39b345e4f6133480be761e67843ed1e367ffdc12054c500b8ba822940f` |
| `c.log` | `2f19b143dad7c82a9fbbb21587024b2ad3ad5560d4f75c4e94d20a220f6dcd80` |
| `d.log` | `097a32f18f05c2e6efa7ce0c85a290fd2a0aa13abeadd839dbe1877615554dd1` |
| `e.log` | `86ff2a15910b125cb9450e0114b2ff07bc33dd2a949173083ba71ed7a9737172` |
| `f.log` | `a251b69a5f511cc94ed447b77202104b3c5ef9af16fd4bf333fbffbdc9ebf550` |
| `g.log` | `b4629f4a3b606c5465e774a0ae6ae82813855e5eb4e615070d85a545aae68cef` |
