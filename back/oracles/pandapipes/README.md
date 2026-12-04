# Références stationnaires pandapipes 0.12.0

Les quatre réseaux GasLib-11, 24, 40 et 135 sont des réseaux artificiels publiés pour les essais. Les fichiers XML de topologie et de nomination sont lus dans le corpus local et contrôlés par les empreintes exactes de [`gaslib-import.sha256`](../../../docs/testing/references/gaslib-import.sha256). Citer Schmidt et al., *GasLib: A Library of Gas Network Instances*, et Pfetsch et al., *Validation of nominations in gas network optimization*. Les données GasLib et leurs dérivés sont attribués sous CC BY 3.0. [Catalogue et fichiers GasLib](https://gaslib.zib.de/testData.html) · [Schmidt et al., 2017](https://doi.org/10.3390/data2040040) · [Pfetsch et al., §2](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=4) · [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/)

## Conditions et équations communes

- Les volumes normaux utilisent la masse volumique commune aux entrées publiées, 0,785 kg/m³, aux conditions 101 325 Pa et 273,15 K. Le gaz idéal de validation prend donc `R = 101325 / (0,785 × 273,15) J/(kg·K)`, une température de 288,15 K et une viscosité constante de `1e-5 Pa·s`. [État de référence dans Pfetsch et al., §2](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=4)
- Les conduites gardent leur longueur, diamètre, rugosité et orientation. Chaque réseau a un seul niveau d'altitude et le convertisseur ramène ce niveau commun à zéro. Pandapipes travaille en pression relative et l'adaptateur applique son atmosphère de référence de 101 325 Pa pour l'échange en absolu. La loi de conduite suit la variante gaz `nikuradse` de la version 0.12.0, avec `λ = 64/Re + [2 log₁₀(D/k) + 1,14]⁻²` et une maille par conduite. Les connecteurs sans perte et les résistances locales `ζ` passent par le composant vanne de pandapipes. La vanne de GasLib-11 est fixée ouverte dans les deux solveurs. [Documentation pandapipes](https://pandapipes.readthedocs.io/en/v0.12.0/) · [Lohmeier et al., annexe A](https://doi.org/10.3390/su12239899)
- Les commandes des organes actifs complètent les nominations publiées pour ce calcul de référence synthétique. Le modèle complet utilise un rapport de pression absolue de 1,03 pour une station sans bypass déclaré, un bypass idéal si `internalBypassRequired="1"` (rapport unitaire), et une consigne aval de 35 bar absolus pour le régulateur GasLib-24. Cette simplification ignore les cartes de machines, leur consommation et leurs pertes terminales. Les limites nodales de pression publiées restent contrôlées avant réduction. Les quatre cas valident les équations passives ; l'étude de faisabilité des organes actifs est prévue au lot L5. [Composant compresseur de pandapipes](https://pandapipes.readthedocs.io/en/v0.12.0/components/compressor/compressor_component.html)
- Le modèle complet et le modèle réduit sont résolus séparément avec `tol_p = tol_m = tol_res = 1e-10`, au plus 100 itérations, et aucun réemploi du point de départ. Après retrait de chaque station ou régulateur orienté `u → v`, le calcul réduit impose la pression oracle en `v` et ajoute `−ṁᵤᵥ` à l'injection en `u`. Un débit inverse en bypass devient une injection en `u`. Si `v` avait un débit imposé ou si `u` avait déjà une pression imposée, une seule condition reste imposée au nœud. Les débits initiaux, masqués et calculés sont consignés dans `reduction.json`. Toute composante équilibrée privée d'ancrage par les coupes reprend la pression oracle de son premier nœud par identifiant. Un îlot non équilibré est rejeté.
- Le convertisseur contrôle la conservation des pressions et débits passifs entre les deux calculs pandapipes. Le harnais compare ensuite tous les nœuds et tous les arcs passifs à 0,1 % relatif, avec un plancher absolu de `1e-9 kg/s` pour les débits de référence proches de zéro. Les comparaisons utilisent l'entrée versionnée et son SHA-256.

## Régénération

Exécuter depuis la racine du dépôt. `GASLIB_DAT` désigne le dossier de données publiques récupéré avec `scripts/fetch-import-corpus.sh`, par défaut `back/dat/`.

```bash
docker build -t gazflow-lv-pandapipes:0.12.0 -f back/oracles/pandapipes/Dockerfile back/oracles
docker run --rm --network none --pull never --platform linux/amd64 \
  --user "$(id -u):$(id -g)" --entrypoint python \
  -v "${GASLIB_DAT:-$PWD/back/dat}:/gaslib:ro" \
  -v "$PWD/docs/testing/references/gaslib-import.sha256:/gaslib.sha256:ro" \
  -v "$PWD/docs/science/validation/cases:/cases" \
  gazflow-lv-pandapipes:0.12.0 /oracle/reduce_gaslib.py \
  --dat /gaslib --checksums /gaslib.sha256 --cases /cases --generated-on 2026-12-04 11 24 40 135
```

Une fois `case.json` généré, l'oracle passif se régénère seul, sans les fichiers XML, via `back/oracles/run.sh pandapipes <id> --generated-on 2026-12-04`.
