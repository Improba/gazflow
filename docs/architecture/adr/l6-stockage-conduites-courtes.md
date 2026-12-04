# L6. Stockage des conduites courtes

## Décision

Une conduite physique discrétisée en une seule maille peut utiliser une quantité de mouvement quasi stationnaire. La loi de perte de charge garde son ajustement exponentiel en altitude et la moyenne des contributions de frottement aux deux ports. Le bilan de continuité conserve le volume physique `A L` et les deux demi-volumes utilisés par le schéma boîte. Pour des ports au débit signé `m_in` et `m_out`, Euler implicite impose

```text
M = A L (rho_in + rho_out) / 2
(M_new - M_previous) / dt = m_in_new - m_out_new
```

Le raccord idéal `ShortPipe` identifie les pressions de ses deux nœuds et son volume est nul. Le maillage d'une conduite courte ne la convertit pas en raccord idéal. Les débits de port restent deux grandeurs distinctes dans le bilan conservatif. [Plan §4.3 et §L6](../../plans/plan-noyau-v2.md) · [Discrétisation boîte sur réseau, Fokken et al., §3.2](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0)

## Vérification

Sur une maille courte de gaz parfait, un relèvement de pression de 75 000 Pa à 300 K augmente la masse volumique de 0,5 kg/m³ pour le gaz synthétique `Rₛ=500 J/(kg·K)`. L'oracle prescrit le débit entrant calculé à la main pour une extrémité fermée et contrôle le linepack. Lorsque les deux ports sont fermés, le même relèvement produit un résidu de continuité égal au débit de remplissage requis. À pression et débit constants, la masse initiale reste piégée. [Sentinelle de la maille courte](../../../back/crates/gazflow-core/tests/transient_box.rs)
