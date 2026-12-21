# Protocole R14 · Écarts de comptage à vérifier

Critères de lecture fixés avant le calcul des scores. Le signal secondaire
est évalué sur les 35 entrées de la [campagne 45](../surveillance45/protocole.md).
Les entrées, les chronologies et les annotations publiées restent identiques.
Ces trajectoires ont servi à la campagne précédente et les six défauts ciblés
ont été placés près des pertes. Les scores décrivent ce banc de bilan simulé.

## Rejeu et invariants

1. Ouvrir un journal neuf par entrée dans le véritable `gazflow-back replay-shift`.
   Rejouer 24 actions, terminer en reprenant le journal et ouvrir une troisième
   fois le journal terminé. Exiger les mêmes reçus au préfixe, un rejeu final
   identique et toutes les clôtures acquittées. Vérifier la chronologie de
   réception et les nombres d’actions et de cycles.
2. Comparer à chaque clôture l’évaluation entière, le verdict, l’état du plan,
   les débits planifiés, la réception et les contrôles d’index avec les reçus
   de référence. Les empreintes du contenu peuvent évoluer avec le signal.
   Reproduire les résultats publiés des campagnes 42, 45 et 46.
3. Un écart à vérifier est une entrée de `receipt.meter_discrepancies` pour
   `up` ou `down`. À sa clôture, le tronçon doit être dans
   `assessment.unobservable_sections`, sans bilan calculé. Exiger un résidu
   et une demi-largeur finis, une borne basse strictement supérieure à
   0,30 kg/s, une indisponibilité pertinente d’index, deux intervalles
   consécutifs de comptage et des entrées admissibles selon la [méthode](methode.md).
   Le banc vérifie aussi la valeur sur les trois débits et les deux différences
   de stock d’après les entrées archivées, avec les mesures effectivement
   disponibles aux clôtures. Un signal sans tronçon ni valeur, sur une clôture
   observable ou émis sur un intervalle isolé invalide le rejeu.

## Scores

Les annotations restent dans le lecteur de résultats. L’indice zéro désigne la
première clôture et l’amorçage. Sur les 32 scénarios appariés, les fenêtres
inclusives sont les clôtures `3+i` à `5+i` pour `up` et `9+i` à `11+i` pour
`down`, avec `i` l’indice de trajectoire. Les trois scénarios historiques avec
index ont des pertes `down` aux clôtures 1 à 3 et 6 à 8.

- Pour les alarmes existantes, appliquer le comptage 45 par épisode et relever
  le tronçon résolu ou l’ambiguïté. Répartir les épisodes entre alarme, écart
  secondaire sur le tronçon annoté en l’absence d’alarme, et absence des deux.
  Publier aussi les éventuels recouvrements et écarts sur l’autre tronçon.
  Pour chaque type de signal, garder la première réception applicable dans les
  clôtures de l’épisode, le délai depuis le début physique et depuis la première
  clôture annotée, et indiquer si la réception précède la fin physique.
- Compter séparément les alarmes et les écarts sur les minutes hors perte,
  avec deux unités pour les écarts. Une minute de rejeu compte une seule fois
  pour une ou deux sections signalées. Une minute-tronçon compte séparément
  sur chaque section. L’amorçage figure à part et reste exclu des dénominateurs
  hors perte. Publier la précision par minute-tronçon pour les écarts,
  les clôtures signalées par épisode et les premiers délais. Si aucun écart
  n’est émis, sa précision est indéfinie.
- Détailler les six essais `late`, `reset` et `outage` avec index selon le
  protocole 46, puis présenter les résultats sur les 35 rejeux. Une clôture
  reçue tard garde son heure d’émission. Les délais se mesurent à la réception
  effective et une réception égale à la fin physique reste à la limite du délai.

## Cas complémentaires

- **Cause commune.** Partir de `0-shared-registers`, où les voies de sortie
  partagent un biais aux minutes 15 à 17. Rendre l’index intermédiaire absent
  autour de ce défaut. Un écart aval hors perte reste possible car les
  débits et les témoins de sortie peuvent partager une erreur. Faire circuler
  l’entrée complète dans le CLI et vérifier la présence du faux signal prévu.
- **Redistribution entre tronçons.** Partir d’un cas à index valides hors
  perte, introduire le même défaut d’index intermédiaire et créer un biais
  de 0,9 kg/s uniquement sur le débit intermédiaire pendant trois minutes.
  Vérifier l’absence d’écart malgré un déficit apparent persistant sur un
  tronçon. Le bilan global est inchangé.
- **Écart isolé.** Partir du cas de cause commune, réduire le biais partagé
  à une seule minute et conserver le même défaut d’index intermédiaire.
  Vérifier l’absence d’écart dans la séquence de clôtures concernée.

Les cas complémentaires sont comptés séparément de la campagne et ne servent
pas au réglage. Un écart est un indice à vérifier, auquel aucun verdict de
perte ni délai d’alarme R14 n’est attribué.
