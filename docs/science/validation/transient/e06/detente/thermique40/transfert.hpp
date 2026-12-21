// Ce fragment complète le tube de référence sans modifier son intégrateur.
struct Transport {
    const Gas& gas;
    using Sample = array<double, 4>; // T, viscosité dynamique, cp, Pr
    vector<Sample> values;

    explicit Transport(const Gas &g) : gas(g), values((g.nr+1)*(g.ne+1)) {
        check(g.nr > 0 && g.ne > 0, "table réelle requise");
        for (auto& sample: values) for (double& value: sample) {
            value = read_number();
            check(value > 0, "transport non positif");
        }
    }

    Sample at(double r, double e) const {
        gas.domain(r,e);
        double x = (r-gas.r0)*gas.sr, y = (e-gas.e0)*gas.se;
        int i = min(int(x), gas.nr-1), j = min(int(y), gas.ne-1);
        x -= i;
        y -= j;
        int stride = gas.ne+1, k = stride*i+j;
        Sample sample;
        for (int l=0; l<4; ++l) {
            sample[l] = (1-x)*((1-y)*values[k][l]+y*values[k+1][l])
                          + x*((1-y)*values[k+stride][l]+y*values[k+stride+1][l]);
        }
        return sample;
    }
};

// Produit f Re, également défini à débit nul.
double friction(double re, double rough_term) {
    if (re <= 2300) return 64;
    const double inv = -1.8*log10(6.9/re+rough_term);
    const double weight = min(1., (re-2300)/1700);
    return 64 + weight*(re/(inv*inv)-64);
}

#include "acier.hpp"

struct Exchange {
    Transport table;
    double rough_term;
    int heat;
    Steel steel;
    double max_re = 0, min_pr = 1e6, max_pr = 0, outside_j = 0, absolute_j = 0;

    Exchange(const Gas& gas, double d, const vector<double>& dx) : table(gas),
        rough_term(pow(read_number()/(3.7*d),1.11)), heat(count(0,2)),
        steel(heat==2 ? count(2,64) : 0, d, dx) {
        check(isfinite(rough_term) && rough_term >= 0 && rough_term < 0.1, "rugosité invalide");
    }

    Vec source(Field& u, double tau, const vector<double>& dx, double diameter) {
        Vec change{};
        for (size_t i=0; i<u.size(); ++i) {
            if (u[i][1] == 0) {
                if (steel.m) steel.step(i,tau,0,0);
                continue;
            }
            const auto [rho,v,e] = primitive(u[i], table.gas);
            const auto [t,mu,cp,pr] = table.at(rho,e);
            const double flow = abs(u[i][1]), re = flow*diameter/mu;
            max_re = max(max_re,re);
            const double a = tau*friction(re,rough_term)*mu/(2*diameter*diameter*rho);
            u[i][1] /= 1+a;
            change[1] -= dx[i]*a*u[i][1];
            if (heat && re > 10000) {
                const double st = 0.023*pow(re,-0.2)*pow(pr,-2./3);
                const double recovery = t + 0.89*v*v/(2*cp);
                const double energy = steel.m ? steel.step(i,tau,st*cp*flow,recovery)
                                              : tau*(4/diameter)*st*cp*flow*(283.15-recovery);
                u[i][2] += energy;
                change[2] += dx[i]*energy;
                min_pr = min(min_pr,pr);
                max_pr = max(max_pr,pr);
                absolute_j += dx[i]*abs(energy);
                if (pr <= 0.7 || pr >= 160) outside_j += dx[i]*abs(energy);
            } else if (steel.m) steel.step(i,tau,0,0);
        }
        return change;
    }

    void report() const {
        if (steel.m) steel.report();
        emit(max_re);
        emit(heat ? min_pr : 0.);
        emit(max_pr);
        emit(outside_j);
        emit(absolute_j);
    }
};
