# Sentinelles stationnaires de régulation L5a

Les [tests réseau L5a](../../../../../back/crates/gazflow-core/tests/steady_l5a.rs)
appellent le point d'entrée public `gazflow_core::steady::solve` sur des réseaux
d'école. Le [relevé rouge](red-baseline.txt) provient du noyau `0c41bea`, avec
ce fichier de tests ajouté. Le noyau reconnaît les topologies mais leur renvoie
`IllPosed` avec `element requires the active hydraulic model`. L'essai de
régulateurs identiques demande explicitement le nom des deux débits indéterminés.
Le refus initial nomme seulement le premier régulateur.

Le raccord semi-lisse vérifie ensuite les mêmes réseaux. Des contrôles
supplémentaires exercent la détection d'une poche qui devient flottante après
un départ connecté, la distinction entre convergence et borne technique
violée, la validation en minimum sous tolérance lâche et la continuation qui
rouvre une cascade depuis le mauvais état chaud sans reprise froide. Le test de partage en aval d'une conduite a d'abord
produit 3 et 3 kg/s arbitraires à 30 bar, puis vérifie le rejet nommé. Un cas
avec deux plafonds indépendants vérifie un partage unique de 2 et 3 kg/s.

Les attentes sont calculées à partir des bilans et des lois physiques du cas
d'école. Le gaz idéal a `Rₛ = 500 J/(kg·K)`, `T = 288,15 K` et
`cₚ/cᵥ = 1,4`. La conduite horizontale a un diamètre de 0,7 m, une longueur
de 30 km et un facteur de Darcy prescrit de 0,01. Les pressions sont absolues.

| Cas | Attendu indépendant |
|---|---|
| A-C1, 70 bar → DN700 → régulateur 20 bar | À la référence de 101 325 Pa et 273,15 K, les 8 m³/s donnent une demande de 5,9352 kg/s. La conduite impose `p_amont² = p_source² − Rₛ T λ L ṁ²/(D A²)`. L'aval reste à 20 bar. Le régulateur et la conduite portent le débit demandé. |
| Arrivée à 15 bar, consigne 20 bar | Avec une perte ouverte nulle, les deux pressions valent 15 bar et le débit vaut la demande de 2 kg/s. |
| Écart inférieur à la perte de référence | Le dénivelé de pression de 5 kPa donne `√0,5 kg/s` avec `K = 10 000 Pa/(kg/s)²`, qu'il soit fourni directement ou calibré sur 10 kPa à 1 kg/s. |
| Injection aval et retour vers une seconde frontière | La frontière aval à 35 bar évacue les 3 kg/s injectés. La pression de l'injection résulte de la perte de la conduite et dépasse 35 bar. Le régulateur amont porte exactement 0 kg/s. |
| A-M4, cascade 30/35 bar | Le premier régule à 30 bar, le second grand ouvert laisse l'aval à 30 bar, les deux débits valent 3 kg/s. Le résultat est également exigé avec un départ où le premier est fermé et le second régule. |
| Régulateurs parallèles à 30/25 bar | La branche à 30 bar porte 6 kg/s. Celle à 25 bar est fermée. |
| Parallèle à consigne unique | Sans statisme, les deux débits indéterminés sont nommés. Avec un statisme identique de 10 000 Pa/(kg/s), les branches portent 3 kg/s chacune et l'aval vaut 29,7 bar. |
| Zone flottante et organe contracté | Une zone sans soutirage, fermée avec une pression précédente de 25 bar, est signalée et conserve cette pression. L'organe dans un même groupe contracté porte un débit nul et est signalé par son nom. |
| Clapet, by-pass et fermeture forcée | Le clapet passant égalise la pression et son inverse porte zéro débit. Le by-pass aménagé porte −2 kg/s dans la borne déclarée. La fermeture forcée découple les deux pressions. |
| Plafond de débit en service | La demande de pression reste non atteinte et la marge de pression disponible fixe la branche à 3 kg/s. |
| A-M3, Cv sous-critique et critique | À 10 bar amont et au rapport calorique imposé, les pertes relatives utiles valent 0,125 et 0,5. Les facteurs d'expansion valent 11/12 et 2/3. Le calcul à la main avec `N₆ = 27,3` vérifie les débits de Cv 100 et 25. [Équations et unités Cv](../../../model/03-cv.md) |

La fermeture de départ du premier régulateur de la cascade isole provisoirement
une zone avec demande. Le test exige sa réouverture et le rétablissement du bilan.
Les modes forcés et les paramètres Cv sont construits selon le contrat de
commande de l'étude. Les 16 premiers essais du commit `5dc2214` échouaient avant le raccordement des organes. Les 21 essais du commit `a9b34f4` passent. La paire de régulateurs sans statisme est aussi testée avec une conduite en amont et des plafonds individuels. Le premier montage laisse libre la répartition des débits. Dans le second, les deux plafonds peuvent imposer un partage unique.

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --test steady_l5a -- --test-threads=1
```

[Audit historique sur le moteur précédent](../legacy-regulation/README.md)
