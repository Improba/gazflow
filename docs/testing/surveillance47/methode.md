# Écart persistant de comptage pendant une indisponibilité d’index

Un exploitant du banc peut examiner les débits et les stocks même si un
index manque. Le [moteur](../../../back/crates/gazflow-study/src/surveillance.rs)
conserve son verdict, ses alarmes et ses propositions de soutirage. Le
[calcul secondaire](../../../back/crates/gazflow-study/src/surveillance/meters.rs)
signale un déficit de masse à vérifier. Il ne valide aucun bilan manquant.
Un biais de comptage peut produire le même signal qu’une perte.

## Quand les mesures permettent la comparaison

La règle porte sur le banc synthétique à deux tronçons, avec des débits
et des stocks mesurés séparément des [index de masse](../../science/model/12-offline-estimation.md#index-de-masse).
La déclaration d’un index est nécessaire. Le calcul utilise uniquement
les observations déjà reçues à la clôture des mesures, cinq secondes après
la fin de chaque minute. Il ignore les corrections ultérieures du stock
conservé pour la clôture suivante. Un traitement avec plus de 60 s de
retard rend la clôture inutilisable. Une livraison tardive au lecteur
conserve le diagnostic établi à la clôture.

À chaque clôture, le moteur exige les observations suivantes.

- Les trois débits locaux, entrée, milieu et sortie, sont des moyennes
  de bonne qualité sur la minute exacte. Les deux stocks sont ponctuels
  et de bonne qualité. Les cinq valeurs retenues sont finies et positives
  ou nulles. La mesure de secours d’un stock peut suppléer la principale.
- À la sortie, le débit local doit avoir le témoin requis sur le
  [banc sans index](../../science/model/12-offline-estimation.md#vérifier-une-livraison-avec-un-volume-tampon).
  Si le tampon est déclaré, son bilan est obligatoire. À défaut de
  tampon, il faut le compteur tiers s’il est déclaré. Sans ces deux
  dispositifs, il faut les deux compteurs locaux. Un index de sortie
  valide ne dispense pas de ce contrôle secondaire.
- Tout conflit constaté sur les mesures de sortie, les stocks ou les
  index interrompt la séquence pour **les deux tronçons**. Un index
  inexploitable, par exemple après une baisse, laisse la comparaison
  possible avec les seuls débits et stocks. La demande prévue et la
  pression ne remplacent jamais une mesure manquante.

Une clôture inutilisable efface les stocks mémorisés et les deux compteurs
de persistance. Il faut trois clôtures admissibles pour disposer à nouveau
de deux intervalles consécutifs. Les stocks de la première clôture servent
de point de départ. Le calcul ne consulte aucune étiquette de perte.

## Calcul et persistance

Sur une minute, avec les débits q en kg/s et les variations de masse ΔM
en kg entre la clôture précédente et la clôture courante, le moteur calcule

```text
r_amont = q_entrée − q_milieu − ΔM_amont / 60
r_aval  = q_milieu − q_sortie − ΔM_aval / 60
r_total = q_entrée − q_sortie − ΔM_amont / 60 − ΔM_aval / 60
```

Le débit intermédiaire disparaît du bilan global. Les bornes absolues du
banc s’additionnent sans hypothèse d’indépendance statistique. Les écarts
types de l’archive D01 n’interviennent pas.

| Résidu | Demi-largeur absolue h en kg/s |
| --- | --- |
| Chaque tronçon | 2 × 0,025 + 2 × 0,5 / 60 = 1/15 |
| Ensemble de la conduite | 2 × 0,025 + 4 × 0,5 / 60 = 1/12 |

Sur chacun des **deux derniers intervalles**, les trois conditions
suivantes doivent être vérifiées.

1. Pour le même tronçon, la borne basse `r − h` dépasse strictement la
   garde R14 de 0,30 kg/s.
2. La borne basse du bilan global dépasse aussi 0,30 kg/s. Un simple
   déplacement de déficit entre les deux tronçons ne suffit donc pas.
3. Aucun bilan local n’indique un apport inexpliqué au-delà des bornes.
   Il faut `r + h ≥ 0` sur chacun des deux tronçons. Tout débordement
   numérique du bilan interrompt la persistance.

À la clôture courante, le tronçon doit encore figurer dans
`assessment.unobservable_sections`. Au moins un de ses deux points de
comptage doit avoir le statut `unavailable` dans `register_checks` à
cette clôture ou à la précédente. Le point intermédiaire est commun aux
deux tronçons. Après une remise à zéro, un index peut déjà être de nouveau
utilisable alors que le bilan principal manque encore du stock précédent.

## Lire le reçu et reprendre un journal

Dans un reçu `gazflow-shift-result/v1`, le champ facultatif
`meter_discrepancies` contient pour chaque tronçon concerné (`up` ou
`down`) le résidu signé de **l’intervalle courant** (`residual_kg_s`)
et sa demi-largeur absolue (`half_width_kg_s`). Le champ est omis quand
aucun tronçon ne remplit les conditions. Son absence ne permet pas
d’écarter une perte. Deux entrées simultanées sont possibles. Le
tronçon désigne les mesures à vérifier. Il ne localise pas une fuite.

Le [journal SQLite](../../../back/crates/gazflow-server/src/shift.rs)
utilise le format GFS2 pour les nouveaux fichiers. La version intervient
dès l’amorce de la chaîne d’empreintes. Le signal est inclus dans
l’empreinte du cycle et celle de sa réception. Une reprise reconstruit
les séquences à partir des mesures aux clôtures d’origine. Un format
inconnu ou une chaîne incohérente entraîne un refus, sans nouvelle
tentative dans un format antérieur. Ces empreintes ne sont pas signées.

Un journal GFS1 conserve son calcul historique sans signal secondaire,
y compris pour la suite du rejeu. La commande l’indique sur la sortie
d’erreur. Pour comparer une même entrée avec le diagnostic secondaire,
utiliser un autre fichier SQLite neuf et conserver l’original. Les
instantanés en mémoire du moteur conservent aussi leur version. La
version 2 mémorise les stocks et les deux compteurs de persistance.

Le [protocole de lecture](protocole.md) sépare les alarmes, les écarts
et les pertes sans signal. Il inclut un biais partagé des instruments de
sortie. La concordance des mesures ne garantit pas la diversité de leurs
sources. Les essais ne permettent pas de conclure à une performance sur
un réseau réel.
