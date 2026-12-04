// Adapter for the NIST AGA8 C++ implementation. Pass values in SI on stdin.
#include "GERG2008.h"
#include <cmath>
#include <iomanip>
#include <iostream>
#include <string>
#include <vector>

int main() {
    SetupGERG();
    std::cout << std::setprecision(17);
    double pressure_pa, temperature;
    while (std::cin >> pressure_pa >> temperature) {
        std::vector<double> x(22, 0.0); // NIST indexes the 21 constituents from 1.
        for (std::size_t i = 1; i < x.size(); ++i) {
            if (!(std::cin >> x[i])) return 2;
        }
        double density_mol_l = 0.0;
        int error = 0;
        std::string message;
        DensityGERG(0, temperature, pressure_pa / 1000.0, x, density_mol_l, error, message);
        if (error != 0) {
            std::cerr << message << '\n';
            return 3;
        }
        double pressure, z, p_d, p_dd, p_td, p_t, u, h, s, cv, cp, w, g, jt, kappa, a;
        PropertiesGERG(temperature, density_mol_l, x, pressure, z, p_d, p_dd, p_td,
            p_t, u, h, s, cv, cp, w, g, jt, kappa, a);
        double molar_mass_g_mol;
        MolarMassGERG(x, molar_mass_g_mol);
        const double rho = density_mol_l * molar_mass_g_mol;
        const double m = molar_mass_g_mol / 1000.0;
        std::cout << z << ' ' << rho << ' ' << cp / m << ' ' << cv / m << ' '
            << jt / 1000.0 << ' ' << w << ' ' << kappa << ' ' << h / m << ' '
            << molar_mass_g_mol / (1000.0 * p_d) << ' '
            << -molar_mass_g_mol * p_t / p_d << '\n';
    }
}
