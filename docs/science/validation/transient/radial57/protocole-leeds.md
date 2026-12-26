# Leeds · Protocole avant comparaison des sorties

Le [recensement](../mesures57/README.md) et la première sortie de
16,35 °C sont connus. Les paramètres qui suivent sont fixés avant
extraction et comparaison de la série de sortie. Il s'agit d'une
confrontation exploratoire aux mesures, sans ajustement, sans critère
de réussite physique et sans sélection ultérieure de variante.

- Réserver à la confrontation l'intégralité de l'échelon côté eau du
  [banc de Leeds](https://doi.org/10.5518/1439),
  `PipelineStepChange`. Ne pas utiliser les sorties du modèle des
  auteurs ni la réponse à l'essai côté sol. Le modèle cylindrique ne
  reproduit pas la puissance à travers le seul bord supérieur du sable.
- [Meibodi et Rees, 2023](https://eprints.whiterose.ac.uk/id/eprint/184944/),
  figure 4 et tableaux 1 et 2. Tube de 15,5 m, rayons 6,8 et 7,5 mm.
  Cuivre à 401 W/(m K), 8 960 kg/m³ et 385 J/(kg K). Le cuivre est
  scindé au milieu logarithmique en deux couches de même matériau
  sans résistance de contact ni isolant ajouté. Sable sec à
  0,173 W/(m K), 1 442 kg/m³ et 667 J/(kg K). Eau à 998 kg/m³
  et 4 181 J/(kg K), vitesse 0,246 m/s, film de 1 551 W/(m² K).
- À défaut de géométrie 2D, remplacer la section de 20 × 20 cm par
  un disque de même aire. Fixer la température externe à l'air moyen
  de 16,2 °C sur tout le périmètre, approximation explicite des
  échanges. Initialiser eau et solides à 16,0 °C. Tester séparément
  l'effet d'un rayon de 4,5 cm (distance au bord libre) et celui d'une
  température initiale de 21,8 °C (divergence des sources).
- Forçage par température d'entrée mesurée, interpolation linéaire
  entre dates nominales espacées de 200 s. Examiner aussi le maintien
  de la dernière mesure de gauche sur chaque intervalle. Conserver les
  écarts de phase, sans synchronisation a posteriori.
- Énergie de l'eau par volumes finis amont, Euler implicite et
  couplage direct au bilan des solides. Réglage principal de 16 mailles
  axiales, pas de 25 s et 32 couronnes de sable. Doubler séparément
  chaque résolution. Contrôler le bilan de l'eau et des solides.
- Comparer la température de sortie mesurée à 1 h, 24 h et 42 h,
  puis le biais signé calcul moins mesure, l'erreur absolue moyenne
  et le maximum absolu sur les 756 dates strictement positives.
  Signaler l'instant du maximum. Publier séparément l'écart initial
  et rappeler que le premier intervalle ne résout pas le transit
  d'environ 63 s. Le relevé à 42 h ne permet aucune conclusion
  expérimentale à 7 j ou 30 j.
