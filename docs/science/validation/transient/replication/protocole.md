# R08 · Protocole avant mesure

Un système unique associe N conduites via N − 1 vannes fermées. Chacune a
deux cellules de 1 800 m, une section de 0,25 m², une pression amont
et un prélèvement aval imposés. Gaz idéal à 256 K, R = 512 J/(kg·K).
Inertie locale, sans frottement ni convection. À l’heure h, pour u = x/L,
la référence est p = 3 145 728 − 16 384 h − u Pa abs,
ρ = p/131 072 kg/m³ et q = 5 + h/4 + (u − 1)/32 kg/s.
La masse par conduite vaut 900 p(h, ½)/131 072 kg.

Pour chaque horizon de 2 puis 24 h, augmenter N de 1 à 16, 256, 2 112.
Comparer la conservation de la seule sortie finale détaillée et celle
de toutes les sorties horaires détaillées. Observer tous les états dans
les deux cas. Chaque point s’exécute dans un processus neuf et compare
le stock à une conduite seule sur le même horizon.

Euler implicite à pas d’une heure. Tolérances relative 10⁻¹⁴ et de
continuité 10⁻¹². Refuser toute perte de couverture, réduction, tentative
rejetée, étape supplémentaire, sortie inattendue ou manquante, valeur
contrôlée non finie, débit non nul dans une liaison, et tout écart
absolu supérieur aux limites suivantes à une heure quelconque.

| Grandeur | Limite |
| --- | ---: |
| Pressions nodales et aux points de conduite | 0,001 Pa |
| Masse volumique aux points | 10⁻⁸ kg/m³ |
| Débits aux points | 10⁻⁹ kg/s |
| Stock global contre référence analytique et N fois le calcul unitaire | 10⁻⁶ kg |
| Masse nette des frontières contre −112,5 N kg par heure | 10⁻⁶ kg |
| Bilan global du pas | 10⁻⁸ kg |
| Bilan global cumulé | 10⁻⁷ kg |
| Défaut de continuité maximal des cellules | 10⁻¹⁰ kg/s |

Mesurer le temps écoulé du calcul avec création et contrôles et le pic
résident du processus Linux. Une mesure absente ou nulle invalide la
recette. Un seul passage en profil optimisé sur poste partagé, Docker
limité à deux CPU et 6 Gio. Aucune cible de vitesse ni de gain mémoire.
