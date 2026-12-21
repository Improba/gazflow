# Une seconde mesure protège-t-elle contre une fausse alerte ?

**Le contrôle des index est facultatif.** Sur huit essais où le débit est
biaisé et l’index indépendant, les fausses alertes passent de 16 minutes à
zéro. En revanche, lorsque l’index est indisponible ou réinitialisé aux
instants critiques, le contrôle manque les 12 pertes des six essais concernés.
C’est pourquoi les archives sans index conservent le comportement précédent.

[Hypothèses physiques](../../science/model/12-offline-estimation.md#index-de-masse) · [Critères avant calcul](protocole.md) · [Détail des décisions](resultats.json)

## Lire une relève

Dans **Transitoire**, ouvrir avec **Lire les résultats** les fichiers de
`essais` qui se terminent par `.result.json`. Les autres fichiers JSON
sont des entrées CLI. Garder la base SQLite locale.

- Dans `0-multiple-registers.result.json`, aller à 00 h 15 UTC.
  Les trois index contredisent les débits pendant trois minutes.
  Comparer à `0-multiple-meters.result.json` qui signale deux minutes
  de perte sans les index. La simulation ne contient aucune perte à cet instant.
- Dans `0-late-registers.result.json`, l’index intermédiaire arrive
  une milliseconde trop tard à 00 h 04. Deux intervalles sont touchés.
  L’absence d’alerte ne permet plus d’écarter une perte.
- Dans `0-shared-registers.result.json`, le biais touche aussi l’index
  de sortie. Les trois contrôles sont compatibles avec les débits,
  pourtant les deux alertes aux minutes 16 et 17 sont fausses.

**Points à examiner uniquement** conserve les contradictions, les index
inexploitables et les mesures locales manquantes. La vue ne transmet
aucune commande. L’heure de départ est fictive, le 2 janvier 1970 à 00 h UTC.

![Trois mesures contradictoires dans la relève](../../assets/index-compteurs.png)

## Résultats appariés

Chaque ligne compare le même scénario avant et après ajout des index
aux trois points. Les mêmes deux trajectoires physiques servent à plusieurs
défauts. Les répétitions ne sont pas des événements indépendants.

| Défaut | Pertes localisées | Minutes en fausse alerte | Minutes indéterminées |
| --- | ---: | ---: | ---: |
| Débits biaisés, index indépendants | 16 → 16 sur 16 | 16 → 0 sur 112 sans perte | 32 → 56 sur 160 |
| Biais étendu à l’index de sortie | 4 → 4 sur 4 | 4 → 4 sur 28 sans perte | 8 → 8 sur 40 |
| Index tardif, remis à zéro ou absent | 12 → 0 sur 12 | 0 → 0 sur 84 sans perte | 18 → 48 sur 120 |

Les pertes durent trois minutes à 0,55 ou 0,65 kg/s, d’abord en amont
puis en aval. Les débits locaux sont construits par conservation en
tenant compte des variations des deux stocks. Il s’agit d’un banc de
comptage. La pression de référence est inchangée et ces signaux ne
constituent pas une simulation hydraulique couplée de la perte. Les deux
fermetures nécessaires conduisent à une première réception à 127 s du
début de chaque perte détectée, soit 67 s après la première clôture.
Aucune des localisations reçues n’est ambiguë. La remise à zéro et la
perte de mesure ciblent délibérément les périodes de confirmation.

Trois essais complémentaires reprennent les [contre-exemples de vingt
minutes](../surveillance42/README.md). Avec un index indépendant exploitable,
`late`, `missing` et `common` retrouvent chacun les deux épisodes aval sans
fausse alerte, avec onze minutes indéterminées. La première réception
arrive 187 s puis 127 s après les débuts physiques. Le premier épisode
subit le retard de la file de publication. Les sept scénarios sans index
restent conformes aux résultats historiques.

## Reproduction

Depuis la racine du dépôt, après la [préparation de Docker](../../quickstart.md),
utiliser un dossier neuf. Les calculs et les reprises du journal sont locaux.

```bash
sortie=$(mktemp -d)
docker compose run --rm --no-deps -T -v "$sortie:/out" back sh ../docs/testing/surveillance45/rejouer.sh /out/campagne
echo "$sortie/campagne/essais"
```

Le [générateur](index.py) lance deux processus par requête. Le premier
s’arrête après 24 actions et le second reprend le journal. Les douze
premières réceptions doivent rester identiques. Le [contrôle](controle.py)
vérifie l’identité des entrées hors index, les motifs minute par minute
sur les seize paires, les fausses alertes, les délais et les dénominateurs.
Le [script](rejouer.sh) inclut les sept scénarios historiques puis les 35
nouveaux journaux. Les fenêtres de perte ne sont fournies qu’au lecteur
de résultats.
