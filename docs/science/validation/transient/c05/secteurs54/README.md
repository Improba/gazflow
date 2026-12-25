# GasLib-4197 avec les bornes publiées

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

Sur les nominations chaudes 1590 et 2476, on compare les réglages à
frontières identiques pour chaque paire. Les [résultats stationnaires](resultats.json)
portent sur 23 270 bornes par état. Les 38 pressions excessives et le
débit inverse de controlValve_1 disparaissent dans les deux cas.

On ferme les vannes 403 et 404 et les régulateurs 1 et 89. Le régulateur
80 tient **54,5 bar absolus en amont**. Les régulateurs 61, 81, 86 et 91
tiennent respectivement 14, 20, 30 et 11 bar absolus en aval. La
[préparation](preparer.py) adapte aussi la valeur initiale du solveur.
Aucune borne ne change. Le [contrôle](verifier.py) vérifie séparément le
service et les frontières. Les commandes diffèrent encore du premier
choix CDF dans 81 groupes sur 413, contre 85 avant réglage. La vanne 22
est absente du réseau. La conformité intégrale au CDF reste ouverte.

## Pourquoi refuser les journées

Les programmes [1590](1590act.json) et [2476](2476act.json) ajoutent
aux commandes du banc une modulation opposée aux sources 7 et 1.
Les essais exploratoires de 24 h donnent les comptes suivants aux fins
de pas, avant correction du stock. Les durées des trajectoires excluent
la recherche de consigne. Les deux calculs partageaient deux cœurs.

| Nomination | Pas | Pressions hors limites | Débits signalés sur régulateurs 2 et 13 puis station 8 | Variation de stock | Durée |
|---|---:|---:|---|---:|---:|
| 1590 | 356 | 0 | 176, 169, 131 | +5 009 kg | 272 s |
| 2476 | 439 | 0 | 190, 236, 159 | +6 716 kg | 342 s |

Les inversions de débit imposent de revoir la commande. Un bilan de
masse fermé ne garantit ni le retour au stock initial ni le respect
des sens de circulation. La [fermeture des trois ouvrages](../isolement55/README.md),
sans débit au départ, supprime ces inversions sur la journée. Les temps dépassent cinq minutes pour 2476.
Ces essais ne prouvent rien entre les fins de pas.

## Reproduire les deux comparaisons

Depuis le dossier back du conteneur de validation, monter en lecture
seule le corpus GasLib complet sous /archive et rendre le sous-dossier
dat/Nominations-4197-v1-20220119 temporaire, vide et inscriptible
(tmpfs). Ne jamais utiliser le répertoire des nominations originales
comme espace de travail. Prévoir un répertoire /out inscriptible.

```sh
cargo build --locked --release -p gazflow-io --example echelle40
d=/app/docs/science/validation/transient/c05/secteurs54
b="$PWD/target/release/examples/echelle40"
python3 -B "$d/preparer.py" /archive dat/Nominations-4197-v1-20220119 /out/cas "$b"
python3 -B "$d/verifier.py" /archive /out/cas > /out/resultats.json
for n in 1590 2476; do
  "$b" --nomination "nomination_hot_$n.scn" "/out/cas/z$n.json" "/out/cas/z$n-seed.json" "/out/jour$n.json" - jour-strict "$d/${n}act.json"
done
```

Le rejeu stationnaire repart de N12. Les essais journaliers exploratoires
utilisaient une amorce préparée séparément. La discrétisation adaptative
peut donc donner des nombres de pas différents au rejeu.
