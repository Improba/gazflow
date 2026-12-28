# Redo the comparison on twenty tests

[Protocol before calculation](protocole.md) · [Read data](lectures.csv) · [Program](banc.cpp) · [Results and limits](README.md)

## Experiment records

The [paper by Hasegawa, Kawaguchi and Tanaka, 1988, pp. 1602–1606](https://doi.org/10.1299/kikaib.54.1602) presents three pipe lengths. On the longest pipe, 443.2 m, points 2 to 6 are located at the ends of branches 1, 5, 10, 15 and 20, counted from the outlet. Points 2′ to 5′ are located in the trunk. Point 7 is at the closed end of the pipe. The supply valve is closed before the test. A hammer blow releases the discharge device. Table 1 and Figure 1 are on page 1603. Section 3.3 defines the delay from atmospheric exposure until a pressure drop of 17% of the initial pressure. Figure 8 and its commentary on page 1605 designate point 6 for this pipe length.

Measurements are available here only in graphical form. Figures 7a and 7b show the delays along the network. We retain the three intermediate abscissas from group 443 m, open circles for the reference case, solid markers for the 5.5 m branches. On Figure 8, read the dashed family for the 443 m pipe and include the triangles. The marks for the reference case and the 1.5 m branches partially overlap, especially at the first orifice. A difference below two reading margins remains indeterminate on this graph. Pixel-by-pixel values do not constitute a new precise measurement at millisecond resolution.

To verify the [estimated centers](lectures.csv), using Poppler 26.05.0, from this directory, excluding the article pages from the repository.

```sh
set -eu
d=$(mktemp -d)
curl -fLsS 'https://www.jstage.jst.go.jp/article/kikaib1979/54/503/54_503_1602/_pdf/-char/en' -o "$d/1988.pdf"
echo "3124e16cece1a98b41d87a4d14476315a46dcc144487a3fb178534674eefc4c6  $d/1988.pdf" | sha256sum -c -
pdftoppm -scale-to 4500 -f 2 -l 2 -x 700 -y 2290 -W 1900 -H 540 -png "$d/1988.pdf" "$d/plan"
pdftoppm -scale-to 4500 -f 4 -l 4 -x 500 -y 1720 -W 1100 -H 2100 -png "$d/1988.pdf" "$d/fig7"
pdftoppm -scale-to 4500 -f 4 -l 4 -x 1700 -y 1800 -W 1100 -H 1060 -png "$d/1988.pdf" "$d/fig8"
echo "$d"
```

In each frame, x increases to the right and y decreases downward, from the upper-left corner. The [reader](comparer.py) interpolates the levels of 0 and 10 s between the frame corners to correct for page tilt. For a coordinate mark at x and y, the read time is given by 10 (y₀(x) − y) / (y₀(x) − y₁₀(x)). A single mark is counted only once. Figures 9 to 11 show other groupings of tests.

## Equations and scheme

On each pipe, the axes originate from the outlet towards the bottom or from the tee towards the end of its branch. The conservative volume-specific variables are U = (ρ, q, E), with q = ρv and p = 0.4 (E − q²/(2ρ)). The [Euler fluxes of the benchmark E06](../rupture40/methode.md) are F = (q, qv + p, v(E+p)). Rusanov is applied at first order, on the averages of adjacent cells, with the maximum velocity of the two
|v| + √(1.4 p/ρ). The bottom uses the flux between the gas and its mirror.
On then handles mass and energy constant braking on the trunk and branches via v ← v / (1 + 0.03 Δt |v| / (2D)). This dissipates kinetic energy in the gas. The time step is 0.27 times the smallest cell size divided by the initial wave speed, and is shortened if necessary to 12 s.

The tee uses the trunk cell containing the branching point. On the trunk side, the lateral flow sees local density and pressure with zero normal velocity. The other state is that of the first cell in the branch. Exactly the mass and energy entering the branch are removed from the trunk. The model neglects axial momentum transport across the lateral face and attributes the transverse reaction to the tee. This assumption introduces no loss coefficient at the tee. It neither describes the three-dimensional field nor a resolved mixture in the connection. The size of this cell decreases with the time step. For 220 cells, there is one cell per branch of 1.5 m and three cells per branch of 5.5 m. The two following grids double these numbers.

## Atmospheric discharge

[Kage, Okubayashi and Kawagoe, 1993, p. 597](https://www.jstage.jst.go.jp/article/isfp1989/1993/2/1993_2_595/_pdf/-char/en#page=3) provide the assumptions of the [protocol](protocole.md). Here, an isentropic area contraction with relative ratio β = 0.8 (d/D)² is used. The flow comes from the state immediately upstream of this contraction, which has the same cross-section as the trunk. Therefore, the contraction pressure does not directly apply to the entire conduit face.

With v and a in the first cell, the positive outgoing Mach number M gives the wave speed c = (5a − v)/(5 + M) via the invariant v − 5a. The boundary velocity is −Mc and the static pressure P = p (c/a)⁷. The flow rate relation is written as follows.

```text
Ptotal = P (1 + M²/5)^(7/2)
Mcol   = min(1, √max(0, 5 ((Ptotal/Patm)^(2/7) − 1)))
φ(M)   = M / (1 + M²/5)³
φ(M)   = β φ(Mcol)
```

The last equality expresses the conservation of flow rate, at constant total temperature and pressure between the two sections. On [0.1], φ increases and Ptotal decreases because (1 + M²/5)/(5 + M)² decreases. The case Ptotal(0) less than or equal to Patm is excluded. Since β < 1, a single root remains, computed by 44 dichotomy. This calculation enables leaving the sonic regime during the test. Even for d = D, the model preserves the contraction borrowed from the article. This choice differs from the free lip of the [isolated tube](../tube49/README.md).

Branches without outlets use interpolation between neighboring centers. With a branch, the last cell of the closed branch is read. The rejection accumulates both mass and energy flows at each time step. Inventories integrate conservative averages over all volumes. For each branch, the local defect is the residual of the final inventory minus the initial inventory, and the signed cumulative value at the tee, expressed in absolute value relative to the initial inventory of that branch. The trace conserves the maximum over the twenty branches. For the trunk alone, these two columns are zero.
