# GasLib-40, contrôle local de la station 4 sur les journées B14

**Décision.** Les trois plages de pression d’aspiration publiées sont
compatibles avec le groupe 4 en compression à 7 000 tr/min. Aux six
extrema synchrones, les écarts absolus entre la prédiction locale et le
banc restent sous 2,535 × 10⁻⁶ Pa au refoulement et 1,21 × 10⁻¹³ kg/s
pour chacun des deux débits. On applique les tolérances B14 de 1 Pa
et 10⁻⁶ kg/s. Aucun ajustement n’utilise le refoulement ni le combustible
du calcul Rust.

| Variante | Instants des extrema d’aspiration (s) | Réserve d’arbre (kW) ≥ | Pompage (kJ/kg) ≥ | Étouffement (kJ/kg) ≥ | Refoulement (bar abs) ≤ |
|---|---|---:|---:|---:|---:|
| Nominal | 34 500 et 78 900 | 1 492,04 | 32,81 | 9,25 | 60,05 |
| Pointe | 34 800 et 81 300 | 1 491,63 | 32,82 | 9,21 | 60,04 |
| Indisponibilité | 38 700 et 84 300 | 1 529,38 | 36,83 | 7,75 | 56,62 |

Les bornes conservatrices portent sur toute la plage comprise entre les
pressions observées de chaque variante, pour le modèle local déclaré.
Les sorties prédites sont confrontées au journal aux **six instants**
où les extrema coïncident. Le débit livré et le combustible sont liés
par conservation de la masse, donc ne constituent pas deux validations
indépendantes.

## Méthode et limites

Le script lit directement les trois XML publics GasLib-40 après contrôle
d’empreinte. La seule branche de `source_3` va vers `innode_4`, le
combustible est prélevé à la source, les pertes aux ports sont nulles.
Le groupe comporte une seule machine. Les hypothèses propres à B14 sont
40 % de la nomination, 0,785 kg/m³ normaux, gaz idéal à 288,15 K,
κ = 1,3, air à 15 °C et PCI de 50 MJ/kg. Les empreintes du réseau et des
trois horaires sont imposées. Les journaux seuls ne prouvent pas la
température de fermeture, à vérifier dans le générateur du banc.

Pour la pression d’aspiration p fournie par le journal et l’injection
fixe M = 63,236111… kg/s, le débit volumique de compression vaut
Q = (M − f) RT/p, avec f en kg/s de combustible. Les polynômes du
fichier .cs donnent la hauteur H en kJ/kg, le rendement η et la puissance
chimique b en kW. La dichotomie résout f = b((M − f) H/η)/50 000 dans
[0, b(Pmax)/50 000]. La pression prévue vaut
p·(1 + 1 000 H·(3/13)/(RT))^(13/3). Le code n’appelle aucun solveur réseau.

Pour toutes les pressions de chaque plage, les valeurs extrêmes de Q
se déduisent directement du rectangle en p et f. Sur cet intervalle,
les quadratiques sont bornées aux extrémités et au sommet s’il est
intérieur. Cela borne la hauteur, le rendement, les deux marges et
la puissance par M·max(H)/min(η). Cette puissance reste sous la limite
de turbine. La loi de consommation croissante envoie donc le segment
de combustible dans lui-même. La dérivée absolue de l’application est
majorée par 0,00254 sur les trois plages, ce qui donne l’unicité du
point fixe. Calcul en double précision, sans arithmétique certifiée.

**Portée.** C’est un contrôle indépendant de l’implémentation locale,
conditionné par une pression issue de GazFlow et par les mêmes cartes
publiques. Il ne valide pas cette pression, les 288 pas individuellement,
le stock ou la dynamique du réseau. Les références TRR154 de B05
remplacent les six stations par des jonctions équipressions, fixent
trois pressions et utilisent une autre sollicitation. La comparaison
stationnaire GasModels emploie aussi des dérivations. Aucun de ces cas
ne fournit une référence externe de la journée active. Pour vérifier
chaque pas localement, publier sur le même horodatage aspiration,
refoulement, vitesse réelle, combustible, débit livré et mode. Une
validation externe exige des mesures ou une seconde trajectoire
indépendante avec les mêmes commandes et le groupe actif.

Les conventions suivent les fiches du dépôt `docs/science/model/04-stations.md`,
`turbo-gaslib.md` et `04a-drives.md`. Données locales du corpus
[GasLib](https://gaslib.zib.de/data.html), Pfetsch et al. (2012),
*Validation of Nominations in Gas Network Optimization*, ZIB Report 12-41.
Les fichiers source ne sont pas redistribués.

## Reproduction

Conserver les deux journaux du [protocole des journées actives](journee.md)
après correction du [diagnostic de départ](equilibre-initial.md). Depuis la
racine, avec le [budget CPU commun](../../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation),
les variables `PREMIER_PASSAGE` et `REJEU` désignent ces journaux de la
campagne originale. Choisir un répertoire temporaire privé vide pour les résultats.

```sh
D=docs/science/validation/transient/b14
python3 -B -m unittest discover -s "$D" -p test_reference40.py
python3 -B "$D/reference40.py" "$PREMIER_PASSAGE" back/dat > "$RESULTATS/controle-1.json"
python3 -B "$D/reference40.py" "$REJEU" back/dat > "$RESULTATS/controle-2.json"
cmp "$RESULTATS/controle-1.json" "$RESULTATS/controle-2.json"
```

Le 17 décembre 2026, six tests ont réussi. Les deux sorties sont identiques.
Leur SHA-256 est `fa1547c04b78a3f2e44e6bbbccb274bc4577b6b88e63a93a04082451a6dd98fd`.
Cette empreinte concerne le format et l’ordre des données de ces deux passages.
Le verdict physique repose sur les écarts et les bornes précédents.

## Vérifier aussi les pas publiés

En conservant les ZIP et les exports du [parcours navigateur F1](../../../../testing/temps-etude-f1.md),
le [lecteur des pas](f1_station40.py) peut contrôler les valeurs de la
station à chacun des 288 instants publiés sur chaque journée. Cette vérification
porte sur les trois profils GasLib-40 d’origine. La même vérification est
possible sur la deuxième campagne si les consignes restent identiques.

```sh
python3 -B "$D/f1_station40.py" rapport-f1.json "$NAVIGATEUR" "$GAZFLOW_B14_ARCHIVES" back/dat
```

Le contrôle exige le rapport des neuf parcours et les six pièces de résultat
et d’entrée associées aux trois calculs sur le réseau à 40 nœuds. Les empreintes
du journal, des exports et des commandes interdisent les substitutions entre
variantes. L’empreinte interne des frontières publiée par le moteur est
contrôlée pour son format et son unicité. Le lecteur ne la recalcule pas.
Il vérifie le mode, la consigne de vitesse, le combustible, les pressions et
les débits de la station aux instants acceptés, puis conserve les pires écarts
et le premier échec. La vitesse utilise le seuil relatif de 10⁻⁸ sur l’échelle
de 11 600 tr/min. Les seuils de pression et de débit restent ceux de B14.

Le code de sortie 2 désigne une preuve incomplète ou incohérente, 1 un écart
physique et 0 l’accord local de la station 4 et des débits aux sorties aux 864 instants. Cette dernière
conclusion reste conditionnée par l’aspiration publiée. Le verdict global de
la recette F1 et celui sur les autres réseaux restent distincts.

### Vérifier les soutirages

Le [contrôle de service](service40.py) reconstitue à chaque pas le débit de
chacune des 29 sorties. Il additionne les flux aux extrémités débouchant
sur le nœud, retranche ceux des ouvrages qui en partent et tient compte
des prélèvements de combustible externes. Le débit amont et le débit aval
d’une conduite peuvent différer. Une valeur manquante rend la preuve
incomplète. Le calendrier du ZIP, les pas de l’export et les instants de
consigne en interpolation linéaire doivent correspondre. L’écart absolu à
la consigne doit rester inférieur ou égal à 10⁻⁶ kg/s.

Lors du [premier passage F1](../../../../testing/temps-etude-f1.md), le lecteur
retrouve les débits prescrits aux 25 056 couples de sortie et d’instant.
Le plus grand écart absolu vaut 3,91 × 10⁻¹⁴ kg/s, sur `sink_25` à 300 s
en indisponibilité. Les 864 pas de la station 4 respectent les critères.
L’écart maximal au refoulement atteint 2,59 × 10⁻⁶ Pa après arrondi par excès.
Ces contrôles portent sur les instants publiés. Ils ne mesurent ni le
cumul effectivement livré entre les pas ni le service fourni sur le terrain.
