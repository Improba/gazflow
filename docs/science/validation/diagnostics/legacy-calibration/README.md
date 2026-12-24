# A-M30, datation des mesures de calibration

Le témoin [a-m30-timestamps.patch](a-m30-timestamps.patch) ajoute un test au moteur historique tel qu’il est livré sur la base de L10 (`db35556`). Le réseau de test comporte une source à 70 bar et une sortie. Deux calculs stationnaires indépendants avec des soutirages de 12 et 18 m³/s donnent les observations. La calibration historique ne reçoit qu’une carte de soutirage. Le témoin appelle sa fonction de prédiction avec les deux observations datées.

| Instant (UTC) | Soutirage (m³/s) | Observation (bar) | Prédiction historique (bar) |
|---|---:|---:|---:|
| 10 h | 12 | 69,6819368 | 69,6819368 |
| 11 h | 18 | 69,2820364 | 69,6819368 |

Le test échoue car les deux prédictions restent égales alors que les observations diffèrent d’environ 0,400 bar. Ce témoin concerne le choix de l’état par l’horodatage. L’expérience jumelle et le contrôle de rang du noyau v2 sont décrits dans la [fiche L10](../../../model/09-calibration.md).

Pour reproduire dans une copie de travail isolée fondée sur `db35556`, appliquez le témoin puis lancez le test dans Docker. L’échec de l’assertion sur les prédictions est attendu. La caisse `gazflow-legacy` n’existe plus dans la révision courante : la commande ne vaut que sur `db35556`.

```bash
git apply --unidiff-zero /chemin/vers/a-m30-timestamps.patch
docker compose run --rm back cargo test --locked -p gazflow-legacy --lib \
  a_m30_timestamps_select_distinct_predictions -- --nocapture
```
