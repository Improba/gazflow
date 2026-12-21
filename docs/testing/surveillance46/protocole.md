# Protocole R14 · Disponibilité des bilans

Critères fixés avant le calcul des nouveaux scores sur les reçus de la
[campagne à index indépendants](../surveillance45/protocole.md). L’unité
d’observation est une clôture à la minute, dans un seul rejeu.

## Diagnostic

1. Lire les reçus de `gazflow-shift-result/v1` dans l’ordre du collecteur. Le
   jeu de tronçons est `up` et `down`. À chaque clôture, exiger que
   `assessment.unobservable_sections` complète exactement les clés de
   `assessment.balances`. Fonder les fenêtres sur ce seul champ. Le
   diagnostic de disponibilité ignore les verdicts, alarmes, conclusions
   sur la pression et étiquettes de perte.
2. Isoler la première clôture, dont les bilans demandent un état antérieur.
   Grouper les clôtures suivantes par tronçon et séries de minutes
   consécutives. Les fenêtres UTC incluent la première clôture et excluent
   la borne suivant la dernière clôture. Conserver la première réception
   de chaque fenêtre.
3. Compter séparément les réceptions strictement plus de 60 s après la
   clôture et les cycles commis sans reçu. Ces derniers forment un suffixe
   et leur disponibilité reste inconnue. Leur position UTC reste inconnue
   si aucun reçu ni première clôture déclarée ne donne l’origine de la
   série. Un reçu tardif garde son état de disponibilité à la clôture.
4. Les contrôles d’index figurent comme contexte du reçu. Une contradiction
   ou une absence de données peut rendre un bilan indisponible. Une
   indisponibilité établit une insuffisance du bilan, sans cause physique
   ni localisation de perte attribuée.

## Notation rétrospective

Exiger les 35 résultats complets de la campagne, vingt cycles reçus chacun.
Les 32 essais appariés croisent les deux trajectoires, huit défauts
(`entry`, `middle`, `exit`, `multiple`, `shared`, `late`, `reset`,
`outage`) et deux versions (`meters`, `registers`). Pour l’indice de
trajectoire `i` égal à 0 ou 1, les clôtures annotées de la perte sont
`3+i` à `5+i` en amont et `9+i` à `11+i` en aval, bornes incluses.
Les trois essais `common`, `late` et `missing` ont deux pertes aval, aux
clôtures 1 à 3 et 6 à 8. Ces fenêtres viennent des scénarios de la campagne
45. La première clôture a l’indice zéro.

Le groupe ciblé est fixé aux six essais `late`, `reset` et `outage`
avec index et les deux trajectoires. Une perte est manquée si aucun reçu
émis dans ses clôtures annotées ne porte d’alarme `simulated_loss`,
localisée ou ambiguë. La mesure de disponibilité est produite avant d’ouvrir
ces alarmes pour établir le dénominateur des pertes manquées.

Une perte manquée est couverte si au moins une de ses clôtures porte
l’indisponibilité du tronçon annoté. Compter par épisode les clôtures
couvertes et indiquer la première réception de ce signal intersectant
l’épisode, même lorsque la fenêtre d’indisponibilité commence plus tôt.
Mesurer son délai depuis le début physique (60 s avant la première clôture
annotée) et depuis cette première clôture. Comparer aussi l’heure reçue à
la fin physique de l’épisode, égale à la dernière clôture annotée.

En dehors de toutes les pertes annotées, compter, hors amorçage, les
minutes où au moins un tronçon est non observable. Une minute tronçon est
comptée une fois sur chacun de ses tronçons, une minute de rejeu une seule
fois même si les deux sont indisponibles. Rapporter ces deux dénominateurs,
ainsi que les groupes ciblés par défaut et par tronçon. Les minutes hors
perte signalées restent des indisponibilités de données. Le protocole ne
fixe aucun seuil de réussite, corrige aucun verdict de perte et ne qualifie
aucune indépendance instrumentale en exploitation.
