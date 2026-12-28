# Coût de la projection des parcelles vers les mailles thermiques

## Cas et critère de comparaison

Le [démarrage brutal](demarrage59.md) impose les échanges dès l'origine
sur 100 m de conduite en débit. Le [contrôleur amorti](demarrage60.md)
conserve la grille de 477 mailles axiales et 20 cellules radiales par
maille. Le premier pas et le minimum restent à 2 ms, le maximum à 4 s.
Le suivi de chaque pas accepté ne conserve dans la série que l'état
final à 20 s. Le relevé du lot 60, avant ajout de l'empreinte de
trajectoire, était de 63,887 s et 13 944 Kio de mémoire résidente.

Le changement porte sur l'accès aux données. Le critère de comparaison
est l'identité des valeurs observées à chaque pas entre exécutables sur
le même poste. Les bornes d'écart à la proposition standard du lot 60,
l'estimation adaptative, le contrôle acoustique des 20 premières
millisecondes et les contrôles de bilan par pas restent en vigueur.

## Projection par intervalles successifs

Dans [le calcul du champ de gaz](../../../back/crates/gazflow-core/src/transient/quality.rs),
les mailles successives découpent la colonne de parcelles selon les
masses hydrauliques cumulées, ramenées au stock des parcelles. Les
moyennes thermiques exigent deux intégrales sur chaque intervalle,
l'une pour les quantités de matière et l'autre pour l'enthalpie
avec énergie potentielle. La température est obtenue par inversion
à la pression et à l'altitude de la maille.

Auparavant chaque intégrale repartait de la première parcelle.
Le [curseur de lecture](../../../back/crates/gazflow-core/src/quality/batches.rs)
garde l'indice de la première parcelle encore utile et la masse
cumulée à son bord gauche. Si la maille coupe une parcelle, le calcul
suivant retrouve son bord d'origine. Le curseur avance seulement
lorsque le bord droit de la parcelle est atteint ou dépassé. La
seconde intégrale part de la même position que la première. Les
sommes de masse et les termes des deux intégrales gardent leur ordre
d'addition. Aucun découpage ou regroupement de parcelles n'est ajouté.

Pour M mailles et N parcelles, chaque passage examine au plus M + N
parcelles en comptant les visites répétées à cheval sur une limite.
Le coût du parcours passe ainsi de O(MN) dans le pire cas à O(M + N)
avec une mémoire auxiliaire constante. Ce résultat porte uniquement
sur la lecture des intervalles. La résolution hydraulique, le transport
et la conduction conservent leurs propres coûts.

Le curseur emprunte une colonne immuable le temps de calculer le champ
d'une conduite. Chaque nouvelle évaluation, y compris sur une prédiction
ou après un rejet, redémarre avec la colonne correspondante. Le sens
du débit ne modifie pas l'ordre de stockage. Les appels isolés et les
moyennes sans transport thermique continuent à partir du début de la
colonne. La relaxation du stockage seule ne déclenche pas ce parcours
thermique.

## Contrôles de non-régression

Le test unitaire compare la lecture successive à une lecture depuis
l'origine pour chaque intervalle, dans les deux ordres de parcelles.
Les teneurs en hydrogène, les températures et les altitudes diffèrent.
Un bord coïncide avec un front et un autre en est distant d'une unité
du dernier chiffre binaire. Les cas couvrent aussi plusieurs parcelles
dans une maille et plusieurs mailles dans une parcelle.

Le [banc de démarrage](../../../back/crates/gazflow-core/tests/transient_multilayer.rs)
alimente SHA-256 en continu avec les nombres binaires à double précision
en ordre petit-boutiste. À chaque pas accepté, il lit successivement
la date, l'erreur normalisée, le stock et les valeurs absolues des
défauts de masse, de concordance avec les parcelles et d'énergie totale.
Suivent la pression et le débit à chacun des 478 points, les températures
des 477 mailles de gaz puis celles des 9 540 cellules solides, dans l'ordre
axial puis radial. Cette empreinte ne couvre ni les essais refusés ni
tous les champs d'une reprise.

## Résultats à 20 s

Sur la version intégrée, les 143 tests unitaires du noyau, dont celui du
curseur, et les 28 tests courts des quatre suites ciblées passent. Le démarrage couplé et les deux
contrôles acoustiques courts sont inclus. Les [refus historiques](demarrage59.md#pourquoi-les-grilles-dorigine-échouent)
à 100 et 10 m de maille restent couverts séparément.

### Première série sur les processeurs 0 et 3

Le binaire A correspond à la base `3c6fa3e8` avec le nouveau banc, le
binaire B à la même base avec le curseur. Les quatre passages utilisent
Rust 1.88.0 sous Docker, le profil `validation`, un seul test à la fois
et une affinité sur les processeurs logiques 0 et 3 sous quota de deux
CPU. Le poste est partagé. Les observations portent sur le processus
de test seul, hors compilation. Les temps CPU cumulent utilisateur et
système. Les pics résidents viennent de `wait4`.

| Ordre | Durée (s) | Temps CPU (s) | Pic résident (Kio) |
| --- | ---: | ---: | ---: |
| A1 | 62,739 | 62,705 | 14 856 |
| B1 | 58,094 | 58,073 | 14 540 |
| B2 | 70,252 | 70,228 | 14 660 |
| A2 | 61,898 | 61,856 | 14 892 |

Le temps écoulé baisse de 7,40 % dans la première paire et augmente de
13,50 % dans la seconde. La moyenne passe de 62,319 s à 64,173 s
(+2,98 %). Le pic résident moyen passe de 14 874 à 14 600 Kio. Les
deux mesures de B sont de part et d'autre du relevé de 63,887 s du
lot 60. Cette série ne suffit donc pas à établir un gain de durée.
Le parcours des intervalles est linéaire et le faible encombrement du
suivi est conservé sur ces passages.

Un essai préliminaire de A a pris 67,07 s et 14 584 Kio. La première
construction de B avait repris le binaire A en cache. Cette série a été
interrompue, puis B recompilé et les empreintes des deux exécutables
vérifiées distinctes avant de recommencer les quatre passages.

### Seconde série sur le seul processeur 3

Les deux mêmes exécutables A et B encadrent une variante C construite
séparément avec le même compilateur et le même banc. Les six passages
successifs sont limités au processeur logique 3, avec un seul fil de
test et un seul fil de calcul. Cet essai a été décidé après la première
série. Les durées des deux séries ne sont pas regroupées.

La variante C ajoute à B le [partage des profils radiaux](../validation/transient/demarrage61/profils.patch).
Les copies d'un état lisent le même profil en mémoire avec `Arc`.
Au premier accès en écriture, `Arc::make_mut` duplique le profil s'il
est encore partagé. Les 138 tests unitaires de cette copie isolée et les
28 tests courts des quatre suites passent. Un test spécifique contrôle
la séparation des historiques à l'écriture et les champs de la reprise.

| Ordre | Durée (s) | Temps CPU (s) | Pic résident (Kio) |
| --- | ---: | ---: | ---: |
| A1 | 58,775 | 57,274 | 14 536 |
| B1 | 53,471 | 51,385 | 14 108 |
| C1 | 54,158 | 52,551 | 14 172 |
| C2 | 53,860 | 51,736 | 14 004 |
| B2 | 52,754 | 51,782 | 14 084 |
| A2 | 60,126 | 58,375 | 14 620 |

Sur ces deux passages par variante, la durée moyenne passe de 59,451 s
pour A à 53,112 s pour B (−10,66 %), puis 54,009 s pour C (+1,69 %
par rapport à B). B est plus rapide que A dans les deux paires sur ce
processeur. La dispersion de la première série ne permet pas de généraliser
ce gain à d'autres conditions d'exécution ou à d'autres réseaux.

**Le noyau conserve B.** Le partage des profils de C augmente la durée
des deux passages par rapport à B. Son pic résident augmente de 64 Kio
dans la première paire et baisse de 80 Kio dans la seconde. La moyenne
de 14 088 Kio pour C contre 14 096 Kio pour B ne montre pas de réduction
reproductible. Ce contre-exemple concerne le suivi qui conserve seulement
l'état final. L'effet sur un historique complet reste inconnu.

### Identité numérique

L'empreinte de trajectoire des dix passages des deux séries est
`ac80115a4bf8497f8482e317442692721141f9cf176554649665b8ef1dfb7755`.
Les calculs donnent 1 375 pas acceptés, 137 rejets et 9 072 étages.
Le plancher CFL maximal atteint 1,598602 ms. L'erreur normalisée
maximale vaut 0,999275. Les défauts maximaux de masse et d'énergie
gaz et solides valent respectivement 6,30 × 10⁻¹² kg et 5,55 × 10⁻⁴ J.

| Grandeur | A, B et C à 20 s | Écart absolu à la proposition standard du lot 60 |
| --- | ---: | ---: |
| Pression aval (Pa) | 2 999 988,568056 | 0,195911 |
| Débit amont (kg/s) | 0,123673569 | 4,42 × 10⁻⁵ |
| Masse de gaz (kg) | 547,547693793 | 3,46 × 10⁻⁶ |
| Gaz dans la dernière maille (K) | 309,827437030 | 4,59 × 10⁻⁶ |
| Première cellule de paroi en amont (K) | 303,03004530141 | 8,39 × 10⁻¹⁰ |

Les amplitudes maximales de pression aval et de débit amont restent de
24,1366 Pa et 0,0305661 kg/s. L'accord entre exécutables vérifie la
non-régression numérique sur cette trajectoire. Les 20 premières
millisecondes disposent aussi du contrôle acoustique linéarisé à
5 %. Le reste du transitoire ne dispose pas ici de mesures de terrain
ou d'une solution analytique.

## Reproduction

Depuis la racine du dépôt, avec l'image backend et les
[quotas du projet](../../testing/cpu-budget.md), lancer les tests courts
et le cas long séparément.

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation \
  -p gazflow-core --lib quality::batches
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer --test transient_multilayer_time \
  --test transient_adaptation57 --test radial_multilayer
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer damped_start_to_twenty_seconds \
  -- --exact --ignored --nocapture
```

Pour isoler le coût du curseur, préparer deux copies de la révision
`3c6fa3e8`. Reporter dans les deux copies le fichier
`tests/transient_multilayer.rs` du lot 61 et dans la seconde uniquement
les changements de `CellScan` de `src/quality/batches.rs`, son test
et la boucle de `src/transient/quality.rs`. Écarter les changements de
fusion isotherme du lot 63 pour isoler cette comparaison.
Ces chemins sont relatifs à `back/crates/gazflow-core`. Construire les
deux exécutables avec le profil `validation` puis mesurer directement
les processus du test long hors compilation. Comparer les lignes
`trajectory sha256`, `endpoint` et `startup`.

### Rejouer C sans modifier B

Depuis la racine d'une copie B, la commande suivante prépare une copie
temporaire dans le conteneur et lui applique le seul patch expérimental.
Le répertoire de compilation est également temporaire. Choisir un
processeur logique accessible à la place de 3 si nécessaire. Sur la
branche intégrée, le même exemple inclut aussi les autres lots dans la
copie de départ. Pour reproduire la comparaison isolée, utiliser B
préparé ci-dessus et y copier le patch à son emplacement sous `docs`.

```sh
python3 -B scripts/cpu/budget.py --workers 1 -- taskset -c 3 sh -eu -c '
  tmp=$(mktemp -d)
  mkdir "$tmp/back"
  cp -R Cargo.toml Cargo.lock crates "$tmp/back/"
  ln -s /app/docs "$tmp/docs"
  ln -s /app/front "$tmp/front"
  cd "$tmp/back/crates/gazflow-core"
  git apply -p0 /app/docs/science/validation/transient/demarrage61/profils.patch
  export CARGO_TARGET_DIR="$tmp/target"
  cargo test --locked --profile validation --lib --test transient_multilayer \
    --test transient_multilayer_time --test transient_adaptation57 --test radial_multilayer
  cargo test --locked --profile validation --test transient_multilayer \
    damped_start_to_twenty_seconds -- --exact --ignored --nocapture --test-threads=1
'
```

Vérifier le passage de `trial_detaches_before_writing_and_preserves_checkpoint_fields`
et l'empreinte de trajectoire. Cette commande contrôle C seul. Pour mesurer
les durées de la seconde série, conserver les trois exécutables distincts et
les lancer hors compilation avec la même affinité dans l'ordre A, B, C, C, B, A.
