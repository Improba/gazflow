# R05 · Réservoir et conduite avec accumulation distribuée

Le [cas sans volume](../README.md) établit le bilan entre un réservoir
et une résistance. Ce banc conserve le réservoir de 1 000 m³ et remplace
la résistance par une conduite de 10 km et de 500 m³. Les deux bilans de
stock interviennent dans le calcul du temps de tenue. L’[exemple
Rust](../../../../../../back/crates/gazflow-study/examples/reservoir_pipe_r05.rs)
couple les entrées de calcul publiques existantes. Il ne modifie ni le
réservoir autonome ni le service HTTP.

## Référence avant calcul

Les [critères et chiffres de référence](criteria.md) et le [témoin
analytique](reference.py) précèdent la résolution numérique. Le témoin
indépendant vérifie les valeurs attendues en déstockage, le contre-exemple
et les équations du mode acoustique au raccordement.

La demande aval atteint 5 kg/s et l’apport extérieur au réservoir vaut
2 kg/s. Dans la solution de déstockage préparée, la conduite fournit
1 kg/s en puisant dans son stock. Le réservoir lui transfère donc 4 kg/s
et perd 2 kg/s nets. Son seuil de 7 200 kg doit être atteint à **5 400 s**.
Le contre-exemple débite la livraison totale au réservoir et garde aussi
la variation du stock de conduite. Il annonce 3 600 s et perd 3 600 kg
dans le bilan global à cet instant. Un troisième calcul maintient les
deux stocks constants avec une alimentation de 5 kg/s.

Une petite onde superposée au déstockage fait varier le transfert à
l’interface. Son profil initial de débit, sa pression initiale et sa
fréquence propre sont définis par les conditions aux limites exactes.
Seul le profil initial entre dans le calcul du moteur. La solution sur
les 16 premières secondes sert à comparer trois discrétisations pour
les pressions, les débits et chacun des deux stocks.

## Résolution du raccordement

À chaque pas de durée h, le banc cherche le débit positif du réservoir
vers la conduite. À partir du même état physique accepté, il applique les
opérations suivantes à chaque débit candidat.

1. `Reservoir::simulate` résout une phase à alimentation et demande de
   transfert constantes. Seules comptent la pression finale du réservoir
   et les masses réellement admises.
2. `transient::step_euler` résout le profil entier avec cette pression
   amont et le retrait aval imposé. L’historique contient les débits,
   pressions et masses volumiques aux points du maillage. L’Euler
   implicite intègre le flux du pas à sa valeur finale.
3. Le défaut d’interface est le débit d’entrée calculé par l’hydraulique
   moins la masse réellement soutirée au réservoir divisée par h. La
   méthode de la fausse position conserve l’encadrement entre zéro et
   la capacité autorisée par le stock et le port. L’extrémité de débit
   déduite du stock est arrondie vers le flottant supérieur pour que
   le test de contact de B07 puisse inclure l’égalité. La masse acceptée
   reste bornée par B07. Une demande non servie dépassant 10⁻⁹ kg ou
   un contact intérieur au-delà de 10⁻⁹ s d’arrondi interdit d’accepter
   le pas.
4. Le banc exige un défaut de débit d’au plus 10⁻¹¹ kg/s en seize
   évaluations au maximum. Il vérifie les débits aux deux ports,
   la pression commune et les bilans. Chaque pas repart de l’état
   précédent sans reprendre les essais rejetés. Une absence de racine,
   une erreur hydraulique ou un dépassement de seuil arrête l’essai.

La tolérance relative de Newton vaut 10⁻¹³ pour cet exemple. La tolérance
de continuité reste à 10⁻¹². Les [critères de bilan](criteria.md) sont
distincts des tolérances de résolution. Les paramètres n’affectent aucun
autre appel. L’intervalle de restitution du contact vient de B07. Il ne
mesure pas une incertitude sur le modèle de conduite.

## Contrôle indépendant et reproduction

Dans le conteneur backend limité, depuis `/app/back`, utiliser un
répertoire de sorties persistant vide. Ces essais ne demandent ni
corpus externe ni IPOPT.

```bash
cargo test --locked -p gazflow-study --example reservoir_pipe_r05 -- --test-threads=1
cargo test --locked --release -p gazflow-study --example reservoir_pipe_r05 -- --test-threads=1
cargo run --locked --release -p gazflow-study --example reservoir_pipe_r05 > /out/pipe.json
```

Le [lecteur Python](verify.py) n’utilise que la bibliothèque standard.
Il contrôle les empreintes des [critères](criteria.md) et du témoin,
l’exhaustivité des sept chroniques puis chaque pas. Depuis la racine
du dépôt, avec les fichiers de sortie accessibles à `/out`, exécuter

```bash
D=docs/science/validation/transient/r05/pipe
python3 -B "$D/reference.py"
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/verify.py" /out/pipe.json > /out/summary.json
```

Le JSON brut conserve le profil initial et chaque profil accepté.
Les débits en kg/s sont orientés du réservoir vers la charge.
Les champs `injected_kg` et `transferred_kg` sont des masses par pas.
Le lecteur reconstitue la masse de chaque cellule par la moyenne des
masses volumiques aux extrémités multipliée par son volume. Les résidus
sont recalculés séparément au pas et depuis l’état initial avec les
conventions suivantes.

```text
réservoir    Δm − injecté + transféré
raccord      transféré − h q(0)
conduite     ΔM − h [q(0) − q(L)]
ensemble     Δm + ΔM − injecté + h q(L)
```

Une modification de profil, d’instant, de masse, de tolérance au
contact ou de flux peut changer un bilan ou une décision. Les
[tests adverses](test_verify.py) exigent le refus de ces incohérences.
Le résumé fournit les erreurs maximales, les rapports de raffinement,
le premier contact, le bilan du contre-exemple et les masses cumulées.

## Premier essai et contrôle de régression

Le premier passage a réussi les trois tests Rust. Le test du premier
contact ne couvrait alors que le maillage à quatre cellules. L’export
des trajectoires a échoué au début du dernier pas de déstockage sur
huit cellules, à 5 250 s, pour un pas de 150 s. Le message était
`no admissible transfer over the whole interval`. Le programme n’a
donc pas produit de famille complète exploitable. L’empreinte SHA-256
du journal de ce premier passage est
`cb831ece6d3db671f182f9513cba68a1eb900bc52c4487781d679b58e671d0c5`.

Le test `terminal_bracket_survives_every_mesh_and_rejects_late_contact`
contrôle désormais les trois maillages de déstockage. Pour chacun il
présente le stock des deux ouvrages juste avant le dernier pas, le
défaut maximal de débit des pas précédents, son intégrale signée et le
défaut de raccordement au débit maximal autorisé. Il exige le contact
au dernier pas et refuse un pas allongé d’une milliseconde qui
franchirait la borne de stock.

La première version acceptait la première racine intérieure sous le
seuil de 10⁻¹¹ kg/s. Même admissible à chaque pas, une suite de défauts
de même signe peut déplacer la borne calculée au dernier pas. La
variante corrigée interpole la sécante depuis l’extrémité qui présente
le plus petit défaut absolu de débit. Elle mémorise le meilleur essai
intérieur admissible et continue à affiner tant que le débit proposé
reste strictement intérieur et que le défaut absolu décroît. Elle
s’arrête aussi en cas de zéro exact ou au plafond de seize évaluations.
Le compte des résolutions inclut le dernier essai sans amélioration.
Le test des deux extrémités, le seuil de débit et le contrôle de contact
restent inchangés. Ni le débit de la solution analytique ni son instant
de contact ne sont transmis à cette recherche.

## Précision hydraulique au dernier pas

Avec la sécante affinée et la tolérance relative hydraulique de 10⁻¹¹,
le contrôle en profil de test a encore refusé trois essais sur quatre.
Le journal a pour empreinte SHA-256
`c110add16f9b3d60b06ca45ec7296de64f2cf62a42ae7498011c883b87b95330`.
Les valeurs ci-dessous sont celles de cet échec, avant modification de
la précision hydraulique.

| Cellules | Pas (s) | Défaut maximal de raccord avant le dernier pas (kg/s) | Défaut à la borne haute du dernier pas (kg/s) |
|---:|---:|---:|---:|
| 4 | 300 | 3,55 × 10⁻¹⁵ | +4,01 × 10⁻¹¹ |
| 8 | 150 | 4,44 × 10⁻¹⁵ | +2,79 × 10⁻¹² |
| 16 | 75 | 2,75 × 10⁻¹⁴ | +3,38 × 10⁻¹¹ |

À 5 100 s sur quatre cellules, le réservoir contient 4,13 × 10⁻⁹ kg
de moins que la référence et la conduite environ autant en plus.
Le défaut global, de l’ordre de 10⁻¹² kg, ne révèle pas ce déplacement
entre les deux stocks. La borne d’alimentation du dernier pas dépend
du seul stock du réservoir. L’écart la réduit de 1,38 × 10⁻¹¹ kg/s.
À cette borne, le débit demandé par la conduite dépasse celui que peut
fournir le réservoir au-delà de la tolérance de port. L’intervalle
admissible ne présente plus le changement de signe requis.

La norme du pas de Newton est relative. À l’échelle de débit de 5 kg/s,
10⁻¹¹ correspond à 5 × 10⁻¹¹ kg/s, au-dessus du seuil de raccord.
Le banc resserre donc cette seule tolérance à 10⁻¹³ pour toutes les
résolutions hydrauliques, soit 5 × 10⁻¹³ kg/s à cette échelle. La norme
du pas ne borne pas à elle seule l’erreur de stock. Le contrôle aux
trois maillages exige toujours la fermeture au débit maximal admissible
et le contact B07. Il vérifie aussi qu’un pas raccourci de 1 ms laisse
un stock strictement supérieur au minimum et que des dépassements
de 10 ns et de 1 ms restent refusés. Aucun état de fin de pas n’est
projeté sur le minimum. Les bornes, la sécante et les critères
indépendants restent inchangés.

## Vérification du 17 décembre 2026

Les quatre tests en profil optimisé ont réussi. L’export comporte sept
trajectoires, 256 pas acceptés et 1 316 résolutions pour le raccordement.
Le lecteur indépendant a vérifié les deux références figées et accepté
les sept trajectoires. Le plus grand défaut cumulé absolu du bilan global
est de 7,28 × 10⁻¹¹ kg après arrondi vers le haut.

| Cellules | Pas de déstockage (s) | Premier contact (s) | Stock du réservoir (kg) | Masse délivrée (kg) |
| ---: | ---: | ---: | ---: | ---: |
| 4 | 300 | 5 400 | 7 200 | 27 000 |
| 8 | 150 | 5 400 | 7 200 | 27 000 |
| 16 | 75 | 5 400 | 7 200 | 27 000 |

En maintien les deux stocks restent constants. Sur l’onde de contrôle,
l’erreur maximale de pression passe de 54,40 Pa à 27,38 Pa puis à 13,74 Pa
pour 16, 32 et 64 cellules. Les contrôles portent sur les profils et les
stocks à chaque instant. Ils ne mesurent aucun délai de calcul terrain.

Empreinte SHA-256 de l’export `c50897c859d74d4c70b61c46e1af7ed02d3a8ad879b7972b99b04713c597ca1f`.

## Domaine

Le régime affine est imposé à l’instant initial. Il n’atteste pas le
transitoire qui suivrait une coupure brusque depuis l’équilibre.
L’onde teste la dynamique d’un seul mode sans frottement ni convection,
à température constante. La méthode du raccordement est limitée à une
conduite et à une phase constante par pas. Le banc s’arrête au premier
contact et ne répartit pas le manque de service après saturation. Il ne
traite pas une loi de soutirage de stockage souterrain, la détente réelle,
les mélanges, les équipements actifs ou des mesures de terrain.
