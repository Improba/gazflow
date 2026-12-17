# Critères du banc R05 avant essai

Le témoin reprend le réservoir B07 à volume fixe de 1 000 m³. Le gaz idéal a une température uniforme de 300 K et une constante spécifique de 500 J/(kg·K). La pression absolue vaut `150 m` Pa avec la masse `m` en kg. Le domaine de stock est de 7 200 à 20 000 kg. Chaque port est limité à 10 kg/s. La masse initiale vaut 18 000 kg. Le réseau de banc contient deux nœuds à même altitude reliés par une résistance de diamètre 0,2 m et de coefficient de traînée 192, sans stockage propre.

## Pression aval imposée, aucune alimentation

La pression aval vaut 2 400 000 Pa absolus. La masse à l’équilibre vaut donc `a = 16 000 kg`. Avec la section `A = π D² / 4`, le volume `V` et le coefficient `ζ`, la loi de perte de charge sans lissage et sa solution continue donnent, jusqu’à égalisation des pressions,

```text
κ = A √(2 R T / ζ) / V
q = κ √[m (m − a)]
dm/dt = −q
m(t) = a cosh²[acosh(√(18000 / a)) − κ t / 2]
```

La substitution `m = a cosh²(y)` donne `dy/dt = −κ/2`. Cette référence ignore la régularisation de débit du moteur. Elle ne sert jamais à calculer le débit transmis au réservoir.

Sur 240 s, comparer les pas de 60, 30 et 15 s par la méthode explicite du point milieu. À chaque division du pas par deux, l’erreur absolue sur le stock final doit diminuer d’un facteur supérieur à trois. Le facteur attendu à convergence est quatre. À 15 s, les erreurs à chaque instant publié doivent rester sous 1 kg et 150 Pa, soit moins de 0,006 % du stock initial. À chaque pas, vérifier la chute de pression à 0,1 Pa près par la formule sans lissage et un débit strictement positif qui décroît. Le cas d’égalité des pressions doit rester immobile.

## Soutirage imposé

- Avec une alimentation de 2 kg/s, une demande de 5 kg/s et dix pas de 400 s, le seuil est atteint à 3 600 s. L’intervalle de restitution doit contenir cet instant et avoir une largeur maximale de 0,1 s à l’arrondi près. À 4 000 s, attendre 7 200 kg en stock, 1 080 000 Pa absolus, 8 000 kg injectés, 18 800 kg soutirés et 1 200 kg non servis. Le réseau reçoit 5 kg/s puis 2 kg/s une fois le seuil atteint.
- À alimentation égale au retrait de 5 kg/s, le stock reste constant. Une coupure d’alimentation de 100 s fait perdre 500 kg. Une reprise à 5 kg/s maintient le nouveau stock. Sans transfert, à 18 000 kg, attendre 2 700 000 Pa aux deux nœuds.
- Les comparaisons de stock et de masses cumulées à débit imposé ont une tolérance de 0,000001 kg. Les pressions de référence du réservoir ont une tolérance de 0,001 Pa.

## Critères communs

À chaque pas et sur chaque chronique, le résidu de masse absolu doit être inférieur à 0,000001 kg. Vérifier les signes des deux injections nodales à 0,000000001 kg/s près. Le débit positif orienté du réservoir vers l’aval doit correspondre au soutirage admis par le réservoir et à l’opposé de l’injection au nœud aval.

Refuser un stock hors enveloppe, un pas non positif ou non fini, une demande négative, une contre-pression conduisant à un retour de gaz, une capacité dépassée en mode pression ou un pas qui franchit l’équilibre. En mode débit, un contact avec une borne à l’intérieur d’un pas exige une subdivision. Aucun pas refusé ne doit produire d’état accepté. Ces tolérances sont des critères de vérification numérique sur banc synthétique.
