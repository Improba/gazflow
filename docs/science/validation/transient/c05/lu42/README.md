# Réutilisation de la factorisation du mélange sur un intervalle

**Note du 25 décembre 2026.** Les calculs transitoires de cette fiche ont été faits en stockage isotherme des conduites, la loi par défaut de l'époque. La loi par défaut est désormais la [relaxation thermique](../../../../model/02-pipe.md#stockage-à-relaxation-thermique). La fiche n'a pas été recalculée et l'écart n'a pas été mesuré ; `pipe_storage: isothermal` rétablit la loi de stockage du calcul publié.

**Sur 150 s de transport à débits imposés, la réutilisation de la LU réduit le temps médian de 16,50 % en gaz homogène et de 22,78 % avec des fronts de mélange.** Les états et les bilans sérialisés coïncident à l’octet près entre les deux versions.

| Cas | Référence (ms) | Avec réutilisation (ms) | Réduction du temps médian | Paires plus rapides |
|---|---:|---:|---:|---:|
| Méthane homogène | 382,53 | 319,40 | 16,50 % | 7/10 |
| 24 parcelles alternées | 409,57 | 316,26 | 22,78 % | 7/10 |

Le [rapport](rapport.json) donne les dix durées en microsecondes par version et par cas. Les processus sont lancés successivement après un échauffement de chaque version. L’ordre des deux versions alterne à chaque paire. Le profil Rust `validation` est optimisé au niveau 2, sous Docker avec un quota de deux CPU sans affinité. Les autres charges de la machine ne sont pas neutralisées. Le tableau compare les médianes de chaque série. La médiane des réductions calculées paire par paire vaut 20,99 % en gaz homogène et 11,87 % avec les fronts. Dans les paires les moins favorables, la nouvelle version a pris respectivement 12,06 % et 13,61 % de temps en plus.

Les écarts de bilan en valeur absolue restent sous 1,68 × 10⁻¹⁰ kg pour la masse et 3,25 × 10⁻⁷ mol pour chaque constituant. Les empreintes couvrent les états et les bilans complets. Elles restent identiques à chaque répétition. Les sept tests de mélange, les dix tests de transport et les six tests de transport thermique passent sur le même profil.

## Contrat numérique

Le [calcul de mélange](../../../../../../back/crates/gazflow-core/src/quality/mixing.rs) résout une matrice creuse commune aux constituants. La diagonale part de 1. Pour chaque transfert direct, on retranche à la ligne du nœud aval et à la colonne du nœud amont le débit reçu divisé par le débit entrant total du nœud aval, si ce dernier est atteint depuis un apport connu. Un nœud inactif conserve sa composition précédente. Un débit significatif sans référence amont reste refusé.

Le [transport](../../../../../../back/crates/gazflow-core/src/quality/transport.rs) conserve le graphe orienté et une seule factorisation LU pendant un intervalle à débits constants. Le type `FixedMixing` emprunte les débits immuables et la liste des transferts de cet intervalle. Il recalcule à chaque front le masque d’accessibilité à partir des apports strictement positifs, le second membre, les références des nœuds inactifs et les contrôles de bilan. Si le masque change, il reconstruit la matrice et la factorise à nouveau. Le dernier échantillon de l’intervalle suit la même règle. L’appel suivant à `advance` construit un nouvel objet, y compris si le réseau est inchangé. Aucun facteur n’entre dans les états sauvegardés.

Les tests du mélange couvrent les nouvelles compositions à masque constant, le retour à une composante inactive puis sa réactivation à très faible débit, la perte d’une référence amont nécessaire et le changement de coefficients entre deux plans de même masque. Le chemin de provenance des injections et le mélange thermique ne partagent pas la LU de composition.

## Cas de mesure

Le [préparateur](cas.py) prend la topologie publique de GasLib-4197 et les débits stationnaires du [scénario dérivé echelle40](../echelle40/README.md). Il conserve les 4 197 nœuds et les 4 466 liaisons. Chaque conduite est initialisée avec sa masse calculée par la densité moyenne des cellules de même longueur et le volume cylindrique XML. Les 929 autres liaisons sont représentées comme transferts directs, dont 609 à débit non nul. Il n’y a pas de soutirage de combustible sur ce point stationnaire. La masse de départ vaut environ 34 323 553 kg. Le défaut nodal maximal des flux d’entrée vaut 1,28 × 10⁻¹¹ kg/s.

Le [banc Rust](essai.rs) applique deux fois un instantané de 150 s à partir d’états distincts. Les 36 entrées à débit positif apportent du méthane pur. Dans le premier essai, toutes les conduites sont uniformes. Le transport progresse tout de même par événements, car les conduites courtes peuvent renouveler leur stock en moins de 150 s. Dans le second essai, la conduite `pipe_1103` débite 106,28 kg/s. Sur les 144 dernières secondes de son stock côté sortie, 24 parcelles de six secondes alternent entre méthane et mélange à 10 % molaire d’hydrogène. Le reste de la conduite contient du méthane. Les fronts et les compositions sont synthétiques.

La mesure couvre `TransportState::advance`, avec préparation des transferts, mélange, circulation des parcelles et contrôles de bilan. La lecture des données, la préparation des colonnes et la sérialisation des sorties sont exclues. Les débits et masses sont imposés. Aucun calcul hydraulique, thermique ou de commande n’est chronométré. On ne peut donc pas appliquer le facteur mesuré à une simulation hydraulique journalière.

[Reproduction](reproduction.md)
