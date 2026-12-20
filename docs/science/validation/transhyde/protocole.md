# Comparaison conditionnelle des variations de stock d’hydrogène

Protocole exploratoire fixé après inventaire des sources, des plages et des sommes de stock, avant calcul des écarts. La géométrie complète, les réglages de toutes les vannes et la référence exacte de pression ne sont pas fournis dans les deux feuilles de cas. On n’ajuste ni diamètre ni rugosité aux pressions. Les cas 2, 3 et 5 utilisent GERG-2008. Le cas 3 sans compression sert à estimer une constante par conduite à partir du stock SIMONE et de la masse volumique GazFlow. Les pressions des deux extrémités proviennent de SIMONE dans **chaque** cas. On teste la variation du stock sur les cas 2 et 5. Les stocks de ces deux cas ne servent pas à construire les entrées du moteur.

Hypothèses principales, H₂ pur, température uniforme 283,15 K, pression absolue égale à la pression manométrique plus 1,01325 bar. Pression représentative de la conduite selon la moyenne de GazFlow, 2/3 (a + b − ab/(a + b)). Calcul de la masse volumique avec le programme h2_binary_properties de gazflow-core, sans interpolation en table. Comparer à la loi idéale aux mêmes conditions et isoler trois sensibilités avec GERG en changeant un facteur à la fois, soit la moyenne arithmétique des pressions, la température moyenne aux extrémités ou la convention +1 bar. Les différences de température supérieures à 0,001 K sont signalées et les tronçons concernés restent inclus.

Rapporter l’écart signé de stock total, la somme des écarts absolus divisée par le stock total SIMONE, les écarts relatifs absolus par conduite en médiane, 95e centile au rang supérieur et maximum. Aucun critère industriel n’est posé. Ne pas traiter la proximité du total comme une preuve de parité du réseau, de prédiction indépendante du stock absolu ou de performance de calcul.

## Vérification complémentaire décidée après le premier essai

La pression moyenne du premier essai sert dans le calcul stationnaire des propriétés de conduite. La lecture de PipeHistory::linepack_kg montre que l’inventaire transitoire utilise deux demi-volumes. On évalue donc cette fonction Rust sur une cellule de volume unitaire avec les deux densités GERG aux extrémités, en utilisant les températures publiées, puis 10 °C partout. L’entrée ne contient aucun stock. On conserve les erreurs du premier essai. Aucun recalage sur les cas 2 et 5.

## Extension aux deux scénarios Papay

Après les essais GERG, appliquer la même formulation à deux demi-volumes aux cas 1 et 4, qui déclarent Papay et Hofer. Garder les deux températures individuelles ou le témoin uniforme, une constante par conduite tirée du seul cas 1, puis tester le cas 4. Le même article couvre les cinq cas. Les années, conditions de charge et lois varient entre scénarios. Même identifiant de conduite supposé désigner le même volume physique entre 2030 et 2045. Le modèle Papay utilise les constantes critiques de l’hydrogène pur de CoolProp (33,1443326883113 K, 1 296 357,6060553084 Pa et 0,00201588 kg/mol). La capacité calorifique idéale de 14 300 J/(kg K) ne participe pas à la formule de densité. Aucun paramètre ajusté. L’applicabilité de cette corrélation à l’hydrogène pur reste à établir.

## Pression masquée à une extrémité

Après les essais de stock, étudier aussi la pression d’une extrémité en évitant de donner cette pression au programme. Les cas 3 et 2 de 2045 déclarent tous deux GERG-2008 et Nikuradze. Pour les 1 691 conduites, ajuster une seule résistance équivalente positive sur la chute signée du cas 3, avec la loi stationnaire de GazFlow, puis prédire la pression du second nœud du cas 2 avec la pression du premier et le débit signé du cas 2. Le second nœud peut être en amont selon le sens réel du débit. Hypothèses, conduite horizontale, température 283,15 K, régime rugueux, paramètre de frottement constant absorbé dans la résistance. Écarter du calcul et dénombrer les cas où le débit d’étalonnage est inférieur à 1 MW en valeur absolue, la chute inférieure à 0,001 bar ou de signe opposé au débit. Conserver les changements de sens. Rapporter les échecs de résolution dans la plage 1 à 150 bar absolus, la médiane, le 95e centile et le pire écart absolu. Comparer à une chute conservée à l’identique et isoler les conduites où le débit signé change d’au moins 10 % du module initial. Les points ont déjà servi au test de stock et ne sont donc pas inédits.


Sur les conduites du cas 3, 185 sont écartées pour débit trop faible puis
680 pour chute trop faible. Aucun signe incompatible ne subsiste. Les
seuils sont appliqués dans cet ordre. Le [rapport de pression](comparaison-pression.json)
compte une conduite une seule fois.
