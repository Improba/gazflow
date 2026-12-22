# R01 · Les six minima d’entrée de GasLib-39

Le [rejeu navigateur](../../../../../scripts/test-gaslib39-browser.cjs)
importe les dix nominations puis réimporte le dernier dossier exporté.
Les six minima gardent leur valeur en Pa absolus et leur interprétation
dans l’[annexe Tables](../../../../architecture/import-tables.md#transmettre-les-minima-de-pression-revus).
Cette vérification de traçabilité ne confirme pas l’intention du fournisseur.

Une revue explicite à **0 barg** préserve la borne effective de pression
aux six entrées d’ouvrage, pour les **dix nominations** du jeu
`GasLib-39-v1-20231119`. Les nœuds amont imposent tous **25 bar absolus**.
La nouvelle borne d’ouvrage de 1,01325 bar absolu garde donc au moins
**23,98675 bar** de marge dans tout état qui respecte le plancher nodal.

## Convention et provenance

Pour les régulateurs et les stations de compression, la documentation
du schéma définit `pressureInMin` à l’entrée de l’ouvrage et demande
une valeur au moins égale à 0 barg. L’unité `barg` sert de défaut quand
l’attribut est omis. Les six champs du réseau publié contiennent
explicitement `value="0.0" unit="bar"`. Interpréter le zéro comme relatif
est une hypothèse de correction cohérente avec la borne du schéma
et la convention GazFlow. Le schéma laisse l’attribut présent explicite.
Aucun correctif signé par le producteur pour ces six champs n’a été trouvé
dans les sources consultées. [Gas.xsd](https://gaslib.zib.de/schema/Gas.xsd) · [Schéma des régulateurs, p. 93](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=93) · [Schéma des stations, p. 105](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=105)

Le dépôt officiel renvoie désormais vers le jeu **GasLibE-39**. Le producteur
indique que les données du réseau et des scénarios ont été reprises sous
ce nouveau nom. Les tests utilisent les octets de la version 20231119.
Le [téléchargement](../../../../testing/corpus/README.md#gaslib-39-diagnostic-des-bornes-à-zéro)
vérifie l’archive GasLibE-39 de 2026 puis reconstitue exactement les treize
fichiers historiques, sans changement des limites ni des valeurs de débit.
Les empreintes de l’archive ZIP et des fichiers extraits sont distinctes. Pour citer le jeu, suivre la demande du ZIB et référencer
la thèse de Felix Hennings. [Journal GasLib](https://gaslib.zib.de/) · [Dépôt GasLibE-39](https://doi.org/10.5281/zenodo.22141135) · [Thèse de Felix Hennings](https://doi.org/10.14279/depositonce-18303)

## Effet sur les dix nominations

| Ouvrage | Nœud amont | Minimum nodal publié, bar absolus |
| --- | --- | ---: |
| `CS_NW` | `I_NW_2` | 25 |
| `CS_SE` | `I_SE_2` | 25 |
| `CV_E` | `I_E_2` | 25 |
| `CV_NE_1` | `I_NE_1` | 25 |
| `CV_NE_2` | `I_NE_3` | 25 |
| `CV_W` | `I_W_2` | 25 |

Les dix fichiers utilisent les mêmes sept points de frontière, deux
entrées et cinq sorties. Les 70 débits ont la borne `both` et suivent
l’unité par défaut du schéma, le millier de m³ normaux par heure.
Aucun fichier de nomination n’ajoute de pression. Le plancher amont
sur les 60 couples nomination–ouvrage reste donc à 2 500 000 Pa
si l’on considère mathématiquement une borne nulle, une borne omise
ou la borne revue de 101 325 Pa. Le débit nommé n’intervient pas dans
cette preuve. Plus généralement, une borne d’ouvrage confirmée jusqu’à
2 500 000 Pa serait couverte par le plancher nodal dans ce réseau. Le
test avec un plancher nodal fictif de 90 000 Pa détecte bien une différence
lorsque ce recouvrement disparaît. [Défaut d’unité des débits, p. 196](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=196)

Cette équivalence porte sur les inégalités de pression à la bride
externe dans les états qui respectent les limites du réseau.
Le parseur strict refuse toujours la valeur absolue nulle. Un test Rust
existant obtient déjà dix imports à partir d’une revue explicite,
et la recette navigateur exerce le refus d’une revue attachée à la
mauvaise empreinte puis le rechargement de la revue. L’audit Python
vérifie indépendamment l’effet sur les contraintes, sans calcul
hydraulique ni essai supplémentaire d’aller-retour des coordonnées.
[Test Rust GasLib-39](../../../../../back/crates/gazflow-io/tests/gaslib39_pressure.rs) · [Diagnostic et recette d’import](../../../../testing/corpus/README.md#gaslib-39-diagnostic-des-bornes-à-zéro)

## Reproduction du mode dérivé

Depuis la racine du dépôt, renseigner `CORPUS` avec le dossier des fichiers
originaux 20231119. Le [lecteur](audit.py) exige les empreintes de la
topologie, du catalogue et du manifeste des dix nominations. Il publie
les six contraintes opposables et les comptes par nomination. Les six
[tests](test_audit.py) contrôlent notamment le refus d’un fichier
altéré et d’une nomination qui ajouterait une borne de pression.

```sh
a=docs/science/validation/nominations/gaslib39
python3 -B "$a/audit.py" "$CORPUS"
CORPUS="$CORPUS" python3 -B -m unittest discover -s "$a" -v
python3 -B "$a/audit.py" "$CORPUS" --emit-review > "$OUT/review.json"
```

La dernière commande est facultative. Elle génère le document dérivé
`gazflow-gaslib-inlet-pressure-review/v1` en déclarant l’hypothèse
`zero_gauge` pour chaque ouvrage, avec la référence atmosphérique de
101 325 Pa et les sources de la décision. Pour rejouer l’hypothèse, joindre ce document comme
`inlet_pressure_review` avec les originaux. Le mode strict et sa traçabilité restent disponibles.
Le répertoire `OUT` doit exister. Aucun fichier du jeu n’est distribué
avec cet audit.

Empreintes SHA‑256 de la sortie du rejeu

- Audit `fe968c022c299574071d91345c6cb61e7573ce7a481f510ec2f8fc4ad42a70ec`.
- Revue `baba7efc054c393839ad8028598c90a7513f9a8aaacc2754eb82ea85b10e1e86`.
