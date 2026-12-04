// Fixed GasLib-11 verification point; link with the pinned NIST GERG2008.cpp.
#include "GERG2008.h"
#include <iomanip>
#include <iostream>
#include <stdexcept>
#include <string>
#include <vector>

struct Caloric {
    double enthalpy;
    double entropy;
};

Caloric methane(double pressure_kpa, double temperature) {
    // The reference implementation caches temperature powers within 1e-7 K.
    // Reset each independent observation in the temperature inversion.
    SetupGERG();
    std::vector<double> x(22, 0.0);
    x[1] = 1.0;
    double d = 0.0, mass;
    int error = 0;
    std::string message;
    DensityGERG(0, temperature, pressure_kpa, x, d, error, message);
    if (error) throw std::runtime_error(message);
    double p,z,pd,pdd,ptd,pt,u,h,s,cv,cp,w,g,jt,k,a;
    PropertiesGERG(temperature,d,x,p,z,pd,pdd,ptd,pt,u,h,s,cv,cp,w,g,jt,k,a);
    MolarMassGERG(x,mass);
    return {1000*h/mass, 1000*s/mass};
}

template<class Property>
double invert(Property property, double value) {
    double low = 300, high = 350;
    if (!(property(low) <= value && value <= property(high))) throw std::runtime_error("invalid bracket");
    for (int i = 0; i < 80; ++i) {
        const double middle = (low + high) / 2;
        if (property(middle) < value) low = middle;
        else high = middle;
    }
    return (low + high) / 2;
}

int main() {
    const double discharge_kpa = 3226.574514298237;
    const Caloric inlet = methane(2500, 300);
    auto at_outlet = [=](double temperature) { return methane(discharge_kpa, temperature); };
    const double ts = invert([&](double t) { return at_outlet(t).entropy; }, inlet.entropy);
    const double head = at_outlet(ts).enthalpy - inlet.enthalpy;
    const double eta = 0.84043116736;
    const double tout = invert([&](double t) { return at_outlet(t).enthalpy; }, inlet.enthalpy + head / eta);
    std::cout << std::setprecision(16) << ts << " " << head << " " << tout << "\n";
}
