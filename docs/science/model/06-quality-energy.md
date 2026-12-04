# Qualité du gaz et livraisons d’énergie en régime stationnaire

Une composition est un vecteur de fractions molaires dans l’ordre des 21 constituants GERG. À chaque entrée en injection, le modèle lit la recette de la requête ou la composition complète importée avec le réseau. Une recette propre à la requête a priorité. Une entrée qui soutire du gaz au point de fonctionnement reçoit la composition calculée au nœud. [Options, entrées et résultats](../../../back/crates/gazflow-core/src/quality/mod.rs)

## Mélange aux nœuds

Pour un mélange de fractions molaires xᵢ et de masse molaire M = Σ xᵢ Mᵢ, la concentration massique en quantité de matière vaut cᵢ = xᵢ/M en mol/kg. Un débit q en kg/s transporte q cᵢ en mol/s. À chaque nœud j, le système résout, pour chaque constituant, la relation

    (Σ q_entrant) cᵢⱼ = Σ q_amont cᵢ,amont + Σ q_source cᵢ,source.

Les sommes portent sur les débits entrants positifs et les apports extérieurs. Le sens effectif des arcs vient de l’hydraulique. Les conduites parfaitement mélangées transversalement transportent leur composition amont. Les débits livrés par les stations et les prélèvements de combustible sont comptés aux ports correspondants. La même factorisation du système amont sert aux constituants présents. Un nœud immobile sans référence de composition figure dans les nœuds indéterminés. Un débit circulant sans référence amont produit une erreur. [Équations et contrôle par constituant](../../../back/crates/gazflow-core/src/quality/mixing.rs)

La boucle stationnaire alterne la résolution hydraulique et la mise à jour amortie des fractions molaires. Elle évalue la masse volumique et les autres propriétés du gaz à la composition de chaque élément. Lorsqu’une table EOS est utilisée, le mélange doit s’exprimer dans la base de ses compositions sources. Pour publier un état, le noyau vérifie la variation de composition et le résidu de conservation au point publié, avec une tolérance plafonnée à 10⁻¹⁰. Si toutes les sources sont identiques, le calcul réutilise la fermeture homogène correspondante. [Coordonnées de la table](../../../back/crates/gazflow-core/src/quality/table_basis.rs) · [Assemblage hydraulique](../../../back/crates/gazflow-core/src/assembly/system.rs)

## PCS, Wobbe et nominations

Les températures de combustion et de comptage font partie de la requête. Chaque nœud reçoit sa composition, sa fraction molaire d’hydrogène, sa température et son pouvoir calorifique supérieur (PCS) en J/mol et J/kg. Le PCS volumique et l’indice de Wobbe supérieur sont en J/m³ aux conditions de comptage. Le noyau les fournit lorsque les conditions d’application du calcul volumique sont respectées. [Méthode ISO 6976, références et unités](calorific-iso6976.md)

Une livraison en énergie fixe une puissance positive P en watts. À chaque itération, la condition de débit au nœud de sortie devient −P/PCS_massique en kg/s. Le résultat rapporte la puissance livrée, obtenue avec le débit effectivement soutiré et le PCS local, ainsi que le débit volumique à la référence déclarée. Une puissance et un débit massique imposés au même nœud constitueraient deux conditions concurrentes et sont refusés.

## Vérification et limites

Dans le Y de référence, chaque entrée apporte 500 mol/s, l’une de méthane et l’autre d’hydrogène. La sortie contient 50 % molaire d’hydrogène et son PCS molaire est la moyenne des deux PCS purs. La variante maillée contrôle le bilan de chaque constituant, y compris sur une conduite stockée en sens inverse. D’autres cas vérifient l’ajustement du débit à puissance constante, l’identité bit à bit de l’hydraulique en composition uniforme et le mélange couplé en température. Le modèle suppose un mélange parfait aux nœuds et néglige la diffusion axiale. [Essais stationnaires](../../../back/crates/gazflow-core/tests/steady_quality.rs)
