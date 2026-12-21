# Vérifier des débits avec des index de masse

Critères écrits avant exécution. Le [cas initial](../surveillance42/protocole.md)
reste identique. Pour chaque fermeture de minute du cas à vingt minutes,
conserver les actions et l’ordre de réception. Ne fournir au moteur aucune
étiquette d’incident. Garde de 0,30 kg/s, deux confirmations, échéance
de cinq secondes, erreurs absolues maximales de 0,025 kg/s par débit
et de 0,5 kg par lecture de masse. Les horloges sont simulées.

1. Refaire les sept cas publiés sans index. Exiger les mêmes résultats.
2. Sur les variantes avec mesure du tampon tardive, stock manquant ou biais
   commun, ajouter trois index directs. Vérifier la détection des pertes
   aval de 0,9 kg/s aux minutes 1 à 3 et 6 à 8. Exiger une localisation
   correcte sans fausse alerte sur les quatorze autres minutes. Mesurer
   la première réception depuis le début physique et depuis la première
   clôture. Les minutes en file d’attente restent dans les résultats.
3. Construire de nouvelles trajectoires de vingt minutes, à demande
   et stocks variables, sur les deux tronçons. Décaler les pertes et
   varier leur intensité. Comparer à observations égales avec et sans
   index. Compter aussi les abstentions, les pertes sans alerte et les
   localisations ambiguës. Aucune exclusion des minutes de panne.
4. Mettre en défaut séparément l’entrée, le milieu, la livraison et
   plusieurs voies à la fois. Tester un retard de 1 ms au-delà de
   l’échéance, une rupture de continuité et un biais étendu à l’index.
   Une indisponibilité doit rester visible. Une cause commune à toutes
   les voies peut rester indiscernable d’une perte.

Aucun classement global de sécurité. Ces trajectoires sont des cas de
bilan construits, sans fréquence représentative des défauts de terrain.
