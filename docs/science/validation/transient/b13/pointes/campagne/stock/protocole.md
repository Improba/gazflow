# Protocole fixé avant les calculs

Un retour du stock total à sa valeur initiale ne garantit pas la répétition de
la journée. Une répartition différente de la masse subsiste dans le réseau et
la source de pression ajuste son débit en réponse aux nominations. La masse
ajoutée aux sources pilotées ne mesure donc pas le stock récupéré. Le cas à
29 stations en dérivation permet d'étudier cette réponse hydraulique. La
comparaison économique sur réseau actif et la provenance du gaz restent à
traiter pour F2. [Protocole B13](../../../README.md) · [Plan F2](../../../../../../../plans/ecarts-simone.md#f2--planification-et-grands-réseaux)

- Conserver GasLib-135, l'équilibre initial, les demandes avec la pointe de
  10 %, la commande à 53 bar absolus sur `source_1`, le débit de `source_3`,
  les bypass, le maillage, la table GERG et les tolérances du témoin.
- Ajouter la même modulation aux injections de `source_2`, `source_4`,
  `source_5` et `source_6`. Partir d'un triangle nul à 0 et 24 h avec sommet
  à 18 h. Si nécessaire, essayer un plateau à retour progressif ou retirer
  une source qui réduit trop la marge. Garder les retours à zéro pour le
  raccord entre deux jours. Exclure les candidats incomplets ou hors bornes.
- Encadrer la racine de la différence de stock à 24 h par deux calculs
  admissibles de signes opposés. Interpoler par sécante dans cet intervalle,
  avec repli par dichotomie. Chercher à réduire l'écart sous 10 kg sur la
  grille adaptative, avec un seuil d'acceptation de 2 619 kg, soit environ
  0,1 % du déficit initial. Appliquer ce seuil aux grilles fixes aussi.
- Vérifier les 135 pressions aux fins de pas, les 99 demandes, les injections
  prescrites et la continuité nodale à 10⁻⁹ kg/s. Exiger une marge positive,
  les 29 stations en dérivation et un bilan cumulé signé à 24 h de valeur
  absolue au plus égale à 0,001 kg. Examiner également les bornes de débit
  nodales et conserver les résultats négatifs.
- Rejouer le même candidat à 150 et 75 s fixes, sans réajuster l'amplitude.
  Comparer aux 24 heures communes de B13. Les seuils de l'adaptatif face à
  75 s sont 100 Pa en pression, 0,01 kg/s en débit et 10 kg en stock. Ceux
  des deux pas fixes sont un quart de ces valeurs. Relever séparément le
  minimum de stock à la résolution de chaque grille.
- Comparer pressions et débits de bout d'ouvrage de l'état terminal à ceux
  de l'équilibre de départ. Rejouer les mêmes profils sur 48 h continues
  pour mesurer la dérive au deuxième jour sans réinitialiser l'hydraulique.
  Appliquer à nouveau les contrôles de service, de marge et de bilan et
  rapporter le stock à 48 h par rapport à 24 h et à l'état initial.
- Chronométrer chaque appel de la CLI, chargement et export inclus, et la
  recherche complète. Mesurer aussi séparément les contrôles jusqu'à la
  production du relevé. Conserver les grandes sorties hors du dépôt.

## Contrôles ajoutés après les premiers résultats

L'écart horaire de stock à 1 800 s a motivé un rejeu à plafond de 900 s avec
le même candidat et les mêmes tolérances, comparé à la référence à 75 s
déjà calculée. La baisse de stock au deuxième jour a motivé une extension
à sept jours continus à 1 800 s, toujours avec les mêmes profils, pour
mesurer la dérive entre journées. Ce calcul compare les 24 états horaires
à phases égales d'un jour au suivant, ainsi que l'état et les marges à
chaque minuit. Le seuil de 2 619 kg permet de situer les dérives de masse
journalières et l'écart de stock cumulé depuis l'équilibre initial.
