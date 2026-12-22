# À quel instant la cuve atteint-elle la pression demandée ?

Sur [50 L d’air](air.json) à 10 bar absolus, la pression passe à 1,5 bar
absolu en **19,832 s si la cuve est isolée thermiquement**, contre
**24,166 s à température constante**. À 21 s, les hypothèses donnent donc
deux réponses différentes. Ce sont deux scénarios de gaz parfait. Ils
ne fournissent ni consigne de sécurité, ni encadrement général d’une
installation. Le [refus des accidents en conduite](../../README.md) reste actif.

[Équations](../../../../../model/blowdown-e06.md) · [Protocole avant comparaison](protocole.md) · [Mesures](mesures.json) · [Vérificateur](verifier.py)

## Comparer deux échanges de chaleur

Dans **Étude transitoire → Décharge de cuve**, choisir **Comparer les
décharges**. Le curseur parcourt les 121 dates, départ inclus. Il permet
de relire une pression en bar absolus, la température en kelvins, la masse
sortie depuis l’origine, le débit instantané et la chaleur cumulée.
L’exemple fixe γ = 1,4, R = 287,053 J/(kg·K), T₀ = 298,15 K et une
contre-pression de 101 325 Pa. Le diamètre effectif de 5 mm donne une
section πD²/4 qui inclut déjà les pertes supposées.

| Résultat sur 45 s | Adiabatique | Isotherme |
|---|---:|---:|
| Fin du régime sonique | 16,910 s | 20,992 s |
| Première atteinte de 1,5 bar abs | 19,832 s | 24,166 s |
| Premier équilibre avec la contre-pression | 28,163 s | 32,747 s |
| Masse sortie | 0,47036 kg | 0,52502 kg |
| Température finale | 155,01 K | 298,15 K |
| Chaleur reçue | 0 kJ | 44,934 kJ |

Le modèle adiabatique atteint la cible plus tôt en évacuant moins de gaz.
La baisse de température participe à la chute de pression. La très basse
température calculée exige de réexaminer l’hypothèse de gaz parfait à
propriétés constantes avant toute transposition. En isotherme, l’énergie
affichée est celle que la paroi devrait apporter. La paroi réelle et ses
échanges ne sont pas calculés.

## Pourquoi le troisième temps dépasse-t-il le temps isotherme ?

Cocher **Ajouter l’échange thermique fini** et entrer **20 W/K**, ou
lancer la même commande avec [air-paroi.json](air-paroi.json). Ce choix
illustre un effet physique. Il ne vient pas d’une mesure de conductance.

À 21 s, le gaz est à 254,02 K et 1,850 bar absolu. La paroi lui a fourni
18,10 kJ. Le gaz se réchauffe déjà. Par la relation pV = mRT, la hausse
de température compense une partie de la baisse de masse. La pression
passe sous celle du cas isotherme en début de vidange, puis la dépasse.
Le régime sonique cesse à 20,430 s. La cible est atteinte à **24,36949 s**.
L’intégration indépendante des bilans situe ce passage entre 24,36949
et 24,36951 s. Ces décimales servent au contrôle numérique.

À 45 s, il est sorti 0,52496 kg. Le gaz est à 297,85 K et la chaleur
reçue vaut 25,79 kJ. La pression dépasse encore la contre-pression
de 0,445 Pa. Dans la réponse, `finite_exchange.equalization_s` reste
`null` même si l’arrondi fait apparaître un débit nul. Cette troisième
série existe uniquement si `wall_conductance_w_k` est fourni, strictement
positif et exprimé en W/K. [Comparaison aux mesures sur deux autres volumes](../echange53/README.md).

## Mesures de laboratoire

Sur les [deux expériences d’air](../README.md), les cinq passages calculés
sous hypothèse adiabatique sont compatibles avec les lectures rapides,
contre deux en isotherme. Sur la décharge lente les comptes s’inversent.
Les dix comparaisons réutilisent les mêmes 96 observations. Plusieurs
franchissements d’une même série ne constituent pas des essais indépendants.

<!-- chiffres:cuvepassages -->
| p/p₀ | Plage rapide | Adiabatique | Isotherme | Plage lente | Adiabatique | Isotherme |
|---:|---:|---:|---:|---:|---:|---:|
| 0,80 | 0,042 à 0,563 | 0,280 | 0,386 | 0,047 à 0,583 | 0,280 | 0,386 |
| 0,60 | 0,461 à 0,965 | 0,654 | 0,883 | 0,566 à 1,102 | 0,654 | 0,883 |
| 0,40 | 1,065 à 1,497 | 1,208 | 1,583 | 1,296 à 1,826 | 1,208 | 1,583 |
| 0,25 | 1,772 à 2,295 | 1,892 | 2,396 | 2,222 à 2,856 | 1,892 | 2,396 |
| 0,15 | 2,501 à 3,227 | 2,690 | 3,278 | 3,148 à 3,988 | 2,691 | 3,280 |
<!-- fin:cuvepassages -->

Les temps de ce tableau sont **sans dimension**, τ = t A a₀/V.
Les plages utilisent les rectangles élargis des symboles de la
[figure 4 de Dutton et Coverdill](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7).
Le diamètre et le volume changent en même temps que la durée. La comparaison
ne permet pas d’identifier la loi de transfert thermique.

## Contrôle numérique

Le [calcul partagé par le serveur et la CLI](../../../../../../../back/crates/gazflow-study/src/vessel.rs)
réutilise le [noyau de décharge](../../../../../../../back/crates/gazflow-core/src/blowdown.rs).
Le pas maximal subsonique adiabatique est V/(256 A a₀).
Sur le premier intervalle qui atteint la cible, 52 dichotomies repartent
chacune du même état gauche. Aucune interpolation graphique n’est utilisée.
Le contrôle par Simpson intègre indépendamment la masse à évacuer divisée
par le débit. Avec u = p/p₀ et n égal à γ ou 1, la masse relative vaut
u^(1/n) et T/T₀ vaut u^(1−1/n). On intègre en u croissant de la cible à 1,
en séparant le changement de régime. Sur 36 passages, le plus grand écart
en temps réduit vaut 2,1 × 10⁻¹³. Doubler les panneaux de 4 096 à 8 192
change la référence d’au plus 7,4 × 10⁻¹⁴. Les deux méthodes partagent la
même loi de débit. Ce test contrôle l’intégration, sans valider la loi physique.

## Rejouer et auditer

Depuis la racine du dépôt, sur un poste autorisé au calcul local.

```sh
docker compose run --rm --no-deps -T back sh -ec '
  cargo build --locked -p gazflow-server --bin gazflow-back
  d=../docs/science/validation/transient/e06/cuve/etude
  target/debug/gazflow-back vessel "$d/air.json"
  target/debug/gazflow-back vessel "$d/air-paroi.json"
  python3 -B "$d/verifier.py" target/debug/gazflow-back --check
'
```

Le bouton **Entrée CLI** produit la même requête en unités SI.
`gazflow-back vessel cuve.json` ou `gazflow-back vessel - < cuve.json`
renvoie le résultat JSON sur la sortie standard. Le code de sortie vaut
0 pour le calcul complet, 2 pour une saisie rejetée et 1 pour un calcul
indisponible. Une cible non atteinte dans la fenêtre laisse `target_s` à
`null`. Un `sonic_end_s` nul au sens JSON peut aussi indiquer un écoulement
déjà subsonique. Les champs de date utilisent les secondes depuis le départ.
**Rapport de cuve** réunit entrée et sortie dans un autre fichier.

L’[API](../../../../../../contracts/openapi-v2.yaml) expose `POST /api/v2/studies/vessel`.
En mode protégé, seuls les rôles Édition et Administration peuvent lancer
le calcul. La CLI refuse ce mode. La requête est limitée à 16 Kio et la
durée à 64 V/(A a₀). La pression cible est strictement comprise entre la
contre-pression et la pression initiale. La section reste constante et
strictement positive. Aucun réseau ni scénario n’est créé.
Le [test navigateur](../../../../../../../scripts/test-vessel-browser.cjs)
vérifie l’export, un refus avant envoi et un horizon trop court pour la cible.
