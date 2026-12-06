# L5a. Pertes fixes des régulateurs GasLib

Les champs `pressureLossIn` et `pressureLossOut` représentent des pertes terminales du régulateur actif. La figure 13 présente aussi des bornes de débit et une représentation par diamètre et coefficient de traînée, sans associer les pertes fixes à un débit nominal. Le by-pass et la fermeture restent des commandes distinctes. [Schmidt et al., §2.2.1, figure 13 et paragraphe suivant](https://optimization-online.org/wp-content/uploads/2015/11/5216.pdf#page=11)

Depuis le lot A1, l'import conserve la loi de perte fixe en service. Le moteur utilise la même régularisation signée que pour une résistance à perte fixe, ce qui donne une perte nulle à débit nul sans débit de référence physique. [Fiche des éléments](../../science/model/03-elements.md#régulateur-en-service)

L'étude peut choisir la loi quadratique de L5a en déclarant un point `(ṁ_ref > 0, Δp_ref ≥ 0)`. Le moteur calcule alors `K = Δp_ref / ṁ_ref²` en Pa/(kg/s)² et `Δp_ouvert(ṁ) = K·max(ṁ,0)²`. Le point conserve la valeur et la source du débit de référence. Si les deux terminaux portent des références distinctes, le moteur calcule chaque coefficient à son propre point et additionne les coefficients.

Une référence peut venir d'un point de mesure ou d'un banc déclaré. Si la source exprime un débit volumique normal, sa base de volume et sa masse volumique normale doivent être documentées avant conversion en kg/s. `flowMax`, un débit de nomination et le débit courant de Newton peuvent servir de référence seulement si la source lie explicitement la perte à ce débit.
