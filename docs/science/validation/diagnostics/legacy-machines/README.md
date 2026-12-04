# Comportement des turbocompresseurs au commit audité

Deux sentinelles sur `45037d4` reproduisent les constats A-M14 et A-M15. Pour une même hauteur adiabatique de 80 kJ/kg, le moteur historique donne un rapport de pression de 1,561107 à un rendement de 0,85 et de 1,681109 à un rendement de 1. Le rapport associé à une hauteur isentropique donnée doit rester identique quand seul le rendement change. Le rendement intervient dans la puissance et la température réelle de refoulement. [Pfetsch et al., §2.3](https://optimization-online.org/wp-content/uploads/2012/11/3694.pdf#page=7)

Deux mesures aux vitesses de 4 000 et 6 000 tr/min bornent également une petite carte d'essai. À 5 000 tr/min, le moteur historique renvoie une limite d'étouffement absente. La sentinelle exige une limite finie à cette vitesse intérieure.

Pour reproduire les deux échecs, utiliser une copie du commit audité et le [patch des sondes](45037d4.patch).

```sh
git apply /chemin/vers/45037d4.patch
docker compose run --rm --no-deps -T back cargo test --locked --lib test_audit_l5b_ -- --nocapture
```
