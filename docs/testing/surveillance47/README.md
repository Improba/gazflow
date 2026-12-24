# R14 · Écarts de comptage à vérifier

Sur les 35 rejeux du banc, l’alarme historique localise 58 des 70 pertes.
Les 12 autres épisodes sont toujours manqués par l’alarme. Chacun reçoit
un écart de comptage sur le tronçon annoté, après 127 s depuis le début
physique et 67 s depuis la première clôture de la perte. Les deux
intervalles nécessaires à la confirmation conduisent à un signal à la
seconde clôture, reçu 7 s après celle-ci. Les 12 écarts arrivent avant
la fin des épisodes de trois minutes.

[Calcul du signal](methode.md) · [Protocole avant score](protocole.md) · [Résultats détaillés](resultats.json)

## Mesures sur les 35 rejeux

| Défaut des index | Pertes avec alarme | Pertes avec écart du bon tronçon, sans alarme | Minutes-tronçons portant un écart pendant la perte |
| --- | ---: | ---: | ---: |
| Index intermédiaire tardif (`late`, 2 essais ciblés) | 0/4 | 4/4 | 8 |
| Index intermédiaire remis à zéro (`reset`, 2 essais ciblés) | 0/4 | 4/4 | 6 |
| Absence des trois index (`outage`, 2 essais ciblés) | 0/4 | 4/4 | 8 |
| Autres cas (29 essais) | 58/58 | 0/58 | 0 |
| Total | 58/70 | 12/70 | 22 |

Le signal secondaire apparaît sur 11 minutes-tronçons en amont et 11
en aval. Les 22 écarts portent sur le tronçon annoté d’une perte.
Sur les 455 minutes hors perte et hors amorçage, on compte zéro écart
pour 910 minutes-tronçons et 24 minutes de fausse alarme historique.
Zéro n’est pas un taux nul. Par la règle de trois, la borne supérieure
à 95 % du taux d’écart sans perte vaut 3/910, soit 0,33 % par
minute-tronçon, et 3/455, soit 0,66 % par minute. Ces bornes supposent
des minutes indépendantes. La persistance sur deux clôtures les rend
dépendantes, et la borne réelle est donc plus haute.
Dans les six essais ciblés, le signal secondaire est absent sur les
78 minutes de rejeu hors perte, soit 156 minutes-tronçons. Les
[indisponibilités de bilan](../surveillance46/README.md), qui ont leur
propre rôle, couvrent les 12 pertes manquées et 6 de ces 78 minutes.

La première alarme revient à 127 s sur 55 pertes et à 187 s sur les
3 autres, après la fin des épisodes pour ces trois cas de file d’attente.
Toutes les premières alarmes identifient le tronçon annoté. Les 70 cycles
reçus plus de 60 s après leur clôture restent dans les 700 reçus comparés.
L’écart à vérifier et l’alarme ont chacun leur délai de réception.
L’[objectif de 120 s du témoin R14](../r14-horloge.md) porte sur les
alarmes. Ces écarts ne constituent aucune détection supplémentaire.

## Trois essais complémentaires

Le biais partagé de sortie de `0-shared-registers` est combiné à une
coupure de l’index intermédiaire, aux minutes 15 à 17. Le débit de sortie,
ses témoins et son index sous-estiment ensemble la livraison. Le moteur
émet deux écarts aval de 0,90 ± 0,067 kg/s, aux clôtures 16 et 17,
pendant une période sans perte et sans alarme. Le déficit est compatible
avec les mesures disponibles malgré l’erreur commune.

Avec le même défaut d’index et un biais de 0,90 kg/s limité au débit
intermédiaire, le déficit amont apparent s’accompagne d’un gain aval
opposé. Le bilan global reste équilibré et aucun écart n’est émis.
Avec le biais partagé limité à la clôture 15, aucun écart n’est émis
dans la séquence des trois clôtures. La persistance évite de relayer
ce défaut isolé.

Les trois essais complémentaires restent distincts des 35 rejeux. La
campagne réutilise les trajectoires et place les indisponibilités ciblées
aux instants choisis. Les fréquences observées ne s’extrapolent pas au
terrain.

## Reproduction

Depuis la racine du dépôt, après la [préparation de Docker](../../quickstart.md),
choisir un dossier de sortie neuf.

```bash
sortie=$(mktemp -d)
docker compose run --rm --no-deps -T -v "$sortie:/out" back sh -ec '
  sh ../docs/testing/surveillance45/rejouer.sh /out/reference
  python3 -B ../scripts/surveillance47/evaluer.py \
    /out/reference/essais /out/rejeu47 target/debug/gazflow-back > /out/resultats.json
  diff -u ../docs/testing/surveillance47/resultats.json /out/resultats.json
'
```

Le [lecteur](../../../scripts/surveillance47/evaluer.py) vérifie les valeurs
à partir des entrées horodatées, puis applique les annotations aux reçus.
Il compare les verdicts, évaluations, contrôles d’index, réceptions et
propositions de débit sur les 700 clôtures. Les commandes vérifient aussi
les résultats des surveillances
[42](../surveillance42/README.md), [45](../surveillance45/README.md) et
[46](../surveillance46/README.md). Les empreintes
sont comparées à chaque ouverture d’un même journal. Un suffixe qui vient
d’être calculé contient les nouvelles durées machine de la prévision D04.

La vérification de compatibilité sur copies des archives a reproduit les
42 journaux GFS1 complets à l’identique. Sur sept préfixes GFS1 arrêtés
à 24 actions, les reçus et empreintes déjà commis sont identiques. Les
reçus du suffixe recalculé conservent leurs décisions et leurs mesures.
Une nouvelle ouverture reproduit aussi les empreintes du suffixe scellé.
