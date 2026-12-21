# GasLib-40 · Rouvrir trois études sur un service vierge

**Les 864 fins de pas sont retrouvées.** La pointe abaisse la pression à
`sink_12` de 37 480,95 Pa par rapport au nominal après 7 h 40. C’est le plus
grand écart en valeur absolue aux 288 instants comparables. L’indisponibilité
est ensuite rejouée et rouverte par son lien. Un fichier altéré doit être
rejeté, même si les trois calculs précédents ont réussi.

| Dossier | Durée du rejeu local (s) | Marge nodale minimale (bar) | Nœud | Instant |
|---|---:|---:|---|---|
| Nominal | 2,300 | 20,821 | innode_7 | 21 h 20 |
| Pointe | 2,314 | 20,828 | innode_7 | 22 h 00 |
| Indisponibilité | 2,301 | 21,013 | source_1 | 0 h 05 |

Les calculs portent sur toutes les bornes nodales, de 1,01325 à 81,01325 bar
absolus, aux 288 fins de pas par étude. Le premier instant est à 300 s.
La pression à la livraison et la marge à la borne la plus proche répondent
à deux questions différentes. L’écart par rapport au nominal ne suffit pas
pour affirmer qu’une borne est franchie.

## Contrôles de passation

L’[essai Chromium](../../../scripts/test-passation40-browser.cjs) emploie une
base vide et un compte éditeur sur un service local protégé. Le navigateur
et le serveur disposent chacun d’au plus un CPU sans affinité. Les durées
du [relevé](navigateur.json) vont de la demande de rejeu à la lecture JSON
dans le pilote, une fois par cas. Elles excluent le démarrage du service,
la sélection du fichier et le rendu complet de l’écran.

Le pilote contrôle chaque marge sur les 40 pressions, l’instant, la couverture,
le stock à 24 h, le rapport comparatif exporté et le catalogue des calculs.
Deux contrôles de refus et une étude complémentaire suivent sur cette instance.

* La durée altérée d’une seconde dans le ZIP sans mise à jour du manifeste
  conduit à HTTP 400. L’ancien résultat et son lien sont retirés de la vue.
* Le résultat CLI de GasLib-11 est interrompu à 60 s sur 60,001 s demandées.
  Le dépassement à 30 s est conservé. La dernière milliseconde passe sous
  la durée minimale d’un pas.
* Le [calcul de 48 h](../../science/validation/transient/b13/pointes/campagne/stock/README.md)
  révèle la baisse du deuxième jour. [Capture du tableau](../../assets/stock-48h.png).

Aucun de ces trois contrôles n’ajoute d’exécution au catalogue. Exécuter
la [recette avec preuves](grille-operateur.md#conserver-le-rapport-produit-sur-un-service-vierge)
avec les variables supplémentaires suivantes pour les contrôles de refus.
Le fichier de 48 h est facultatif.

```sh
export GAZFLOW_PASSATION40_TAMPERED="$DOSSIER/complement.zip"
export GAZFLOW_PASSATION40_PARTIAL="$DOSSIER/partiel.json"
export GAZFLOW_PASSATION40_CYCLE="$DOSSIER/deux-jours-out.json"
```

Le [contrôle ZIP](../../../scripts/passation40/alterer.py) produit le complément.
Pour le cas partiel, reprendre le [témoin CLI et HTTP](../../../back/crates/gazflow-server/tests/offline_transient.rs)
avec la dernière rupture de pente à 60 s. Le binaire de cet essai a rendu
le code 3 et un résultat lisible.

## Changement de moteur

Les dossiers d’origine datent de `fb7224f`. La comparaison stricte du
[lecteur](../../../scripts/passation40/rapport_reprise.py) refuse bien de
déclarer les ZIP identiques. La [migration contrôlée](migration.json)
utilise une option explicite, ajoutée à la commande de la grille opérateur.

```sh
--moteur-cible-sha256 8b940a8a4d142750177e93c7b26987d084afd0fb295e090c27b0e4fb24be82e5
```

Fournir le condensat du binaire testé indépendamment du ZIP. Le binaire
local utilisé ne porte pas de révision Git embarquée. Si le binaire en porte
une, préciser aussi `--revision-cible`. La version de départ reste obligatoire
pour ces archives. Chaque manifeste est vérifié. Réseau, scénario, calendrier
et publication concordent octet par octet. Le profil de compilation, les
options et le verrou de dépendances restent inchangés. Le seul enrichissement
admis de la synthèse est le bilan nodal, recalculé à partir de chaque
pression. Les états publiés, le modèle, le diagnostic d’équilibre et les
autres valeurs de la synthèse coïncident. Le calendrier du rejeu est contrôlé
contre celui du scénario. Ce lecteur vise ces trois journées sans violation.

Le test de logiciel ne vaut pas passation humaine. La [fiche à remettre](fiche-ingenieur.md)
et la grille d’observation restent séparées de ce corrigé.

## Contrôle de la semaine

Un second passage complet contrôle également la [semaine pilotée](../../science/validation/transient/b13/pointes/campagne/stock/grilles.md#une-semaine-continue).
La variable `GAZFLOW_PASSATION40_WEEK` désigne le fichier CLI de 1 092 pas
sur la grille resserrée. Chromium relit les sept stocks et les sept variations
et vérifie l’absence de création d’un calcul. Le [tableau complet](../../assets/stock-168h.png)
provient de ce passage supplémentaire.
