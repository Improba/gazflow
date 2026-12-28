> English translation. [Original evidence file](protocole.md) preserved verbatim.

# Test 11: effect of local friction and wall interactions

Exploratory protocol defined after reading the [first HEOS test](../paroi_reelle/README.md) and before computing these variants. No coefficients adjusted at passage transitions. Preserve its geometry, mesh, 171 ms window, and data. Use 5.13 MPa absolute, 283.15 K, and the HEOS table at 64 × 128 intervals.

Compare the published reference case based on Darcy constant 0.010 to three new laws on 512, 1 024 and 2 048 cells. Test a smooth pipe, then assume an equivalent roughness of 0.25 µm using the local Haaland equation without heat. On this last hypothesis only, add convection towards a wall at 283.15 K, with a recovery factor of 0.89 and a Colburn law evaluated in the gas. Test only the turbulent contribution above 10 000 in Reynolds number. Follow the limits of the Prandtl domain. The average roughness Ra does not determine the equivalent sand roughness.

Require conservation of mass, momentum, and energy to within 10⁻¹⁰ of the absolute value of each integrated boundary flux. Report results for the 55 couples with identical censures and origins per level at PT201. To retain a trace of this single experiment, require on the two finest grids the 42 observed passages, zero additional passage, and reduced mean absolute error for both the 42 and the 55 time steps compared to the Darcy constant calculation on the same grid. Specifically verify PT212 at 20 bar and PT213 at 15 bar. The absence of a crossing does not alone establish a good pressure. There is neither secondary adjustment nor extension of the engine domain.
