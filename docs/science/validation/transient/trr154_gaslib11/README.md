# TRR154 GasLib-11, scénario sinusoïdal

Le corpus TRR154 met à disposition les conditions aux limites sur 24 h et un état calculé à t=0. La page du projet et le répertoire GasLib-11 des auteurs contiennent une seule paire `.bcd` / `.state`. Une comparaison des pressions ou débits calculés après t=0 demande une autre référence numérique avec les mêmes équations. [Catalogue TRR154](https://www.trr154.fau.de/transient-data/) · [Dossier GasLib-11 des auteurs](https://github.com/TRR154/InstationaryGasNetworks/tree/main/GasLib-11)

## État initial et fermetures

Gabriel et Krug indiquent au §2.2 que l'état initial est calculé avec les équations stationnaires ISO4 (1a) et (1b). Le débit massique est constant par conduite. La pression est discrétisée en différences finies implicites sur une grille régulière, en évaluant le terme de frottement et celui de gravité au point aval du pas spatial. L'optimisation minimise la somme des différences de pression des compresseurs. Le facteur de Darcy est `λ = [2 log₁₀(D/k) + 1,138]⁻²`. Les équations impliquent la relation effective `ρ = p/c²` à célérité constante. Le fichier indique `c = 340 m/s`, soit `c² = 115 600 m²/s²`. Le rapport ne décompose pas cette fermeture en paramètres de composition, de température ou de compressibilité. [Gabriel et Krug, §2.2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf#page=7)

La figure 1 du rapport montre un exemple de métadonnée `pipemodel=ISO2`. Le fichier FAU utilisé pour cette comparaison omet ce champ. L’[autre distribution sur GitHub](../b05/README.md) contient cette métadonnée ISO2. Les deux sources sont identifiées séparément. L'identification ISO4 ci-dessus vient de la méthode de calcul documentée au §2.2. [Rapport, §1.1 et §2.2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf)

## Inventaire pour A-H3

| Fichier | Contenu | Unités XML | SHA-256 |
| --- | --- | --- | --- |
| `GasLib-11-sinus_5000_60-initial.state` | Pressions et débits à t=0 aux nœuds et sur les conduites, avec profils spatiaux. Différences de pression pour les organes concernés. | `bar`, `kg_per_s`, `m`, `m_per_s` | `a4ca44941c0db7b9466c5745605f72b75b59559b2cf19c7c98153a46417cac07` |
| `GasLib-11-sinus-InputData.bcd` | Pressions d'entrée constantes et retraits de masse sinusoïdaux, échantillonnés toutes les 60 s de 0 à 86 400 s. | `bar`, `kg_per_s`, `s`, `m_per_s` | `309b61faf5cd3727448ad87549b0d38aa5cc629fff33d901f9b17daf01ba931e` |

`bar` est converti en Pa absolus pour les pressions et en Pa pour les différences de pression. Le signe des débits de frontière est positif à l'injection et négatif au prélèvement. Le §2.1 explique que les retraits ont été calculés à l'origine à partir d'une nomination volumique GasLib et d'une masse volumique normale. Le `.bcd` fournit déjà les débits massiques à utiliser. [Gabriel et Krug, §1.1 à §2.2](https://www.trr154.fau.de/wp-content/uploads/2022/01/Report.pdf)

[`scripts/fetch_test_corpus.sh`](../../../../../scripts/fetch_test_corpus.sh) récupère les deux fichiers sous `docs/testing/corpus/external/transient/gaslib-11/`. Le rejeu quantitatif A-H3 à t=0 utilise les mêmes fermetures avec les stations coupées aux pressions de refoulement reconstruites. La matrice compare à l'intégrale analytique et la fiche conserve séparément l'écart descriptif aux sorties FAU. La trajectoire après t=0 reste à qualifier. [Validation scientifique historique](../../../../archive/v1/validation.md)

## Reproduction du cas initial

Après récupération du corpus, le script recalcule le problème d'arbre
conditionné par la fermeture de V01 et les deux minima de pression
actifs. Il exige les empreintes des trois fichiers sources. L'empreinte
du fichier réseau `GasLib-11.net` est
`80b97b511e67446d0c4c5a349177702bd1ad17986864b31434f8e2816752b2b4`.
Le dépôt GitHub des auteurs fournit une autre version du scénario
initial, qui publie des retraits différents. La version utilisée ici
est la paire FAU du tableau. [Cas de validation](../../cases/v4_trr154_gaslib11_initial/README.md)

```bash
scenario=docs/testing/corpus/external/transient/gaslib-11
output=docs/science/validation/cases/v4_trr154_gaslib11_initial
python3 docs/science/validation/transient/trr154_gaslib11/replay_initial.py \
  back/dat/GasLib-11.net \
  "$scenario/GasLib-11-sinus-InputData.bcd" \
  "$scenario/GasLib-11-sinus_5000_60-initial.state" "$output"
./scripts/validation.sh validation
```
