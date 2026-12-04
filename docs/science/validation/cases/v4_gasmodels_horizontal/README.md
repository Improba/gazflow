# Faisabilité d’une conduite horizontale avec GasModels.jl

Le cas impose 5 MPa à une entrée et un soutirage de 10 kg/s à la sortie d’une conduite horizontale de 20 km. Les deux nœuds ont des bornes techniques de 3 à 6 MPa. La production de l’entrée s’ajuste dans ses bornes de 0 à 40 kg/s. L’adaptateur convertit le cas neutre en MatGas SI et conserve les mêmes identifiants dans le résultat publié.

Le modèle WPGasModel de GasModels.jl 0.13.4 impose la relation non linéaire de Weymouth à facteur de Darcy constant. Le coefficient de pression au carré dépend de la célérité isotherme choisie, avec c² = RₛT. IPOPT doit retourner une solution locale et un point primal faisable pour que l’adaptateur publie des valeurs. Un solveur local qui échoue laisse le cas non résolu. [Formulation de faisabilité](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/prob/gf.jl) · [Calcul de la résistance de conduite](https://github.com/lanl-ansi/GasModels.jl/blob/v0.13.4/src/core/data.jl)

La pression aval vaut 4 904 091,547203528 Pa sous GasModels et 4 904 091,547203527 Pa avec la relation analytique. Le débit vaut 10 kg/s dans les deux calculs. Le seuil relatif 10⁻⁶ contrôle les unités et la fermeture du modèle sur ce cas V4. [Données d’entrée](case.json) · [Sortie GasModels](oracle.json) · [Solution analytique](analytic.json)

```sh
docker build --platform linux/amd64 -t gazflow-lv-gasmodels:0.13.4 -f back/oracles/gasmodels/Dockerfile back/oracles
back/oracles/run.sh gasmodels v4_gasmodels_horizontal --generated-on 2026-12-04
```
