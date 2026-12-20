# MFS4 · Identifiabilité par bilan de masse sur H₂-SimNet `down`

Les mesures R12 ne ferment pas le bilan de masse. MFS4 demeure libre même
si la variation de stock et les débits de fuite sont supposés connus
exactement. Le débit d’alimentation n’est ni observé ni prescrit. Cette
conclusion est structurelle et indépendante de la précision des capteurs.

## Frontières et stock

L’export `save_model_data_down.m`, le sous-système 462 et la topologie
Simscape relient chacun des débits CSV à son emplacement physique.

| Flux | Bloc | Position et statut |
| --- | ---: | --- |
| Alimentation | 55 | Source contrôlée de différence de pression en sortie du réservoir 1, sans mesure de débit |
| MFS1 | 311 | Rejet G5 vers le réservoir 316 |
| MFS2 | 210 | Entrée de la chambre 205 de 1 m³, interne au réseau si l’on compte son stock |
| MFS3 | 218 | Rejet G3 vers le réservoir 200 |
| Rejet G4 | 222 | Restriction vers le réservoir 224, sans mesure de débit |
| Rejet G6 | 215 | Restriction vers le réservoir 217, sans mesure de débit |
| MFS4 | 196 | Entre la source de pression 111 et l’entrée de la conduite P6, avant le réservoir final 195 |

Le volume des six conduites P1/P2/P3/P4/P7/P8 en amont de MFS4 est
86 290,8 m³. Les sept conduites ont la compressibilité dynamique activée.
P6, qui porte 376,8 m³ en aval de MFS4, est exclue du volume de contrôle
principal. Si on exclut également la chambre, son débit MFS2 traverse la
frontière. En prenant les sorties positives, la conservation donne

\[
q_{\mathrm{MFS4}} = q_{55}-q_{\mathrm{MFS1}}-q_{\mathrm{MFS2}}
-q_{\mathrm{MFS3}}-q_{\mathrm{G4}}-q_{\mathrm{G6}}
-\frac{d}{dt}\sum_{i\,\in\,\{1,2,3,4,7,8\}} m_i.
\]

Si on inclut la chambre, sa masse entre dans la somme et MFS2 disparaît
de l’équation globale, puisqu’il mesure un transfert de masse interne.
Les réservoirs et les trois sources prescrivent des pressions ou des
écarts de pression. Leurs commandes ne fournissent aucun débit imposé.

## Preuve par une perturbation des débits

On suit le chemin suivant de l’alimentation à MFS4. Les nombres sont les
identifiants de blocs Simscape.

```text
réservoir 1 → source 55 → conduites 47 et 48 → source 239
→ conduites 49, 309, 106 et 221 → restriction 172 → source 111 → MFS4 196
```

À un instant donné, ajouter un même δ à chacun des débits du chemin, aux
deux extrémités de chaque conduite traversée. Cette perturbation ajoute
simultanément δ à l’entrée et δ à la sortie de chaque conduite. Elle
conserve le débit net de chaque jonction, la variation de masse dans chaque
conduite et les trois débits observés. Elle laisse aussi inchangés les
rejets G4 et G6. MFS4 varie pourtant de δ. Le programme construit cette
perturbation, calcule le résidu de chaque équation de jonction et vérifie
qu’il vaut zéro. Si on élargit la frontière jusqu’au réservoir 195, le
même argument traverse aussi P6 et se ferme sur le rejet non mesuré vers ce
réservoir. Dans ce cas MFS4 devient un flux interne.

La preuve concerne les équations de conservation seules. Ajouter les lois
de perte de charge, les états thermiques et la dynamique de Simscape
contraindrait les débits du chemin. Une reconstruction par ce moyen serait
un autre problème que le bilan causal des mesures. Fixer la température ou
les soutirages manquants par convention ne fournit pas ces observations.

## Mesures qui fermeraient le bilan

- Sur le volume principal, il faudrait mesurer le débit massique à la
  source 55 ainsi que les deux rejets G4 et G6, ou mesurer leur différence
  nette agrégée. Il faudrait aussi mesurer la masse de gaz interne des six
  conduites, ou l’état de densité représentant chacune d’elles.
- Les douze blocs de sondes exportent des pressions de jonction et ont la
  voie de température désactivée. Les volumes sont connus, mais les états
  internes de densité et de température ne le sont pas. Un calcul du stock
  à partir de la pression nécessite un champ ou un état moyen de pression
  et de température par conduite ainsi que les propriétés effectives du
  gaz. Les deux pressions terminales seules ne déterminent pas cet état.
- Un bilan local sur la seule conduite P6 suffirait en ajoutant un
  débitmètre à l’entrée du réservoir 195 et une mesure du stock dans P6.
  MFS4 se déduirait du rejet mesuré plus la variation de ce stock. En
  discrétisant la conservation sur les dates de mesure, on obtiendrait un
  débit moyen sur la dernière fenêtre complète, ce qui fixe sa datation
  causale.

Aucun estimateur ni intervalle par bilan n’est évalué ici. Les erreurs de
calibration ne renseignent pas l’amplitude des flux libres de la preuve.
Les nouvelles séries n’apportent pas d’instrumentation supplémentaire
établie sur ces frontières.

## Reproduction du certificat

Ce contrôle s’exécute avec la bibliothèque standard de Python et l’archive
locale déjà disponible. Il ne lit que le `.slx` nominal `down` et le
script d’export, sans lancer MATLAB ni lire les CSV.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B audit.py "$HOME/Downloads/H2-SimNet-Dataset.zip" > nouvel-audit.json
cmp audit.json nouvel-audit.json
```

L’empreinte du modèle correspond à celle du dossier D01. Deux exécutions
ont produit le même certificat, avec un résidu nul à chaque jonction. Le
contrôle refuse une perturbation dont le dernier raccord manque.
