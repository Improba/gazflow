// Banc autonome Hasegawa 1988, unités SI. Voir protocole.md et README.md.
#include <algorithm>
#include <array>
#include <cmath>
#include <iomanip>
#include <iostream>
#include <stdexcept>
#include <string_view>
#include <vector>

constexpr double p0 = 591000, patm = 101000, D = 0.0276, L = 443.2;
constexpr double rho0 = p0 / (287 * 288), area = 3.141592653589793 * D * D / 4;
constexpr double friction = 0.03 / (2 * D);
constexpr int tees = 20;
constexpr std::array<int, 5> tee_id{0, 4, 9, 14, 19};
constexpr std::array<double, 5> tap{11.2, 99.8, 210.6, 321.3, 432.1};

struct State {
    double rho = 0, q = 0, e = 0;
    State operator+(State b) const { return {rho+b.rho, q+b.q, e+b.e}; }
    State operator-(State b) const { return {rho-b.rho, q-b.q, e-b.e}; }
    State operator*(double k) const { return {rho*k, q*k, e*k}; }
    double pressure() const { return 0.4 * (e - 0.5*q*q/rho); }
};

struct Gas {
    State u, flux;
    double v, p, a, speed;

    explicit Gas(State x) : u(x) {
        v = x.q / x.rho;
        p = x.pressure();
        a = std::sqrt(1.4 * p / x.rho);
        speed = std::abs(v) + a;
        if (!(x.rho > 0 && p > 0 && std::abs(v) < a && std::isfinite(speed)))
            throw std::runtime_error("état intérieur hors domaine");
        flux = {x.q, x.q * v + p, v * (x.e + p)};
    }
    State wall() const { return {0, flux.q + speed * u.q, 0}; }
};

State rusanov(const Gas &l, const Gas &r) {
    return ((l.flux + r.flux) - (r.u - l.u) * std::max(l.speed, r.speed)) * 0.5;
}

// Flux massique réduit en fonction du Mach dans la conduite ou au col.
double phi(double mach) {
    double h = 1 + mach * mach / 5;
    return mach / (h*h*h);
}

State outlet(const Gas &g, double ratio, bool &sonic) {
    // Axe orienté de la sortie vers le fond. Invariant v-5a fixé par le gaz.
    double lo = 0, hi = 1, total = 0;
    auto sound = [&](double m) { return (5*g.a - g.v) / (5 + m); };
    auto throat = [&](double m) {
        total = g.p * std::pow(sound(m) / g.a, 7) * std::pow(1 + m*m/5, 3.5);
        return std::sqrt(std::max(0., 5 * (std::pow(total / patm, 2./7) - 1)));
    };
    if (!(throat(0) > 0)) throw std::runtime_error("rentrée d’air");
    for (int i = 0; i < 44; ++i) {
        double m = (lo + hi) / 2;
        if (phi(m) < ratio * phi(std::min(1., throat(m)))) lo = m;
        else hi = m;
    }
    sonic = throat(lo) >= 1;
    double c = sound(lo), v = -lo * c, p = g.p * std::pow(c/g.a, 7);
    double q = 1.4 * p / (c*c) * v;
    return {q, q*v + p, v * (3.5*p + q*v/2)};
}

// Un seul flux par face. Le tronc reçoit aussi les échanges latéraux.
struct Pipe {
    double dx;
    std::vector<State> cell, net;
    State admitted;
    double heat = 0;
    Pipe(int n, double length)
        : dx(length/n), cell(n, State{rho0, 0, 2.5*p0}), net(n) {}

    void differences(State left, double dt) {
        admitted = admitted + left * (area*dt);
        Gas prev(cell.front());
        for (size_t i = 1; i < cell.size(); ++i) {
            Gas next(cell[i]);
            State right = rusanov(prev, next);
            net[i-1] = left - right;
            left = right;
            prev = next;
        }
        net.back() = left - prev.wall();
    }

    void update(double dt, double &cfl, double h) {
        for (size_t i = 0; i < cell.size(); ++i) {
            State x = cell[i] + net[i] * (dt/dx);
            // Freinage local à énergie totale constante.
            double v = x.q / x.rho;
            x.q /= 1 + dt * friction * std::abs(v);
            if (h > 0) {
                constexpr double cv = 287 / 0.4;
                double capacity = x.rho * cv;
                double gap = capacity * 288 - 2.5 * x.pressure();
                double gain = -gap * std::expm1(-4*h*dt / (D*capacity));
                x.e += gain;
                heat += gain * (area*dx);
            }
            cell[i] = x;
            cfl = std::max(cfl, Gas(x).speed * dt/dx);
        }
        if (cfl > 0.5) throw std::runtime_error("CFL");
    }

    State stock() const {
        State sum;
        for (State x: cell) sum = sum + x;
        return sum * (area * dx);
    }

    double pressure(double x) const {
        double pos = x/dx - 0.5;
        int i = static_cast<int>(pos);
        return cell.at(i).pressure() * (1-(pos-i)) + cell.at(i+1).pressure() * (pos-i);
    }
};

void simulate(int n, double nominal, double diameter_mm, double y, double h) {
    Pipe main(n, L);
    std::vector<Pipe> arms;
    std::vector<int> ports;
    if (y > 0) {
        int count = std::lround(y / (L/220)) * (n/220);
        for (int i = 0; i < tees; ++i) {
            int k = 1;
            while (tee_id[k] < i) ++k;
            double f = double(i-tee_id[k-1]) / (tee_id[k]-tee_id[k-1]);
            double x = tap[k-1] + f * (tap[k]-tap[k-1]);
            ports.push_back(static_cast<int>(x/main.dx));
            arms.emplace_back(count, y);
        }
    }
    double ratio = 0.8 * std::pow(diameter_mm/27.6, 2);
    double dx = arms.empty() ? main.dx : std::min(main.dx, arms[0].dx);
    double dt = 0.27 * dx / std::sqrt(1.4 * p0/rho0);
    double time = 0, cfl = 0.27, choked = 0;
    std::array<double, 4> hit{-1,-1,-1,-1}, previous{p0,p0,p0,p0};
    while (time < 12 && *std::min_element(hit.begin(), hit.end()) < 0) {
        double step = std::min(dt, 12-time);
        bool sonic = false;
        State out = outlet(Gas(main.cell[0]), ratio, sonic);
        if (sonic) choked += step;
        main.differences(out, step);
        for (size_t i = 0; i < arms.size(); ++i) {
            int j = ports[i];
            State x = main.cell[j];
            Gas port({x.rho, 0, 2.5 * x.pressure()});
            State lateral = rusanov(port, Gas(arms[i].cell[0]));
            arms[i].differences(lateral, step);
            // Réaction du raccord sur l’impulsion transversale.
            main.net[j] = main.net[j] - State{lateral.rho, 0, lateral.e};
        }
        main.update(step, cfl, h);
        for (auto &arm: arms) arm.update(step, cfl, h);
        for (size_t j = 0; j < hit.size(); ++j) {
            double p = arms.empty() ? main.pressure(tap[j+1])
                                    : arms[tee_id[j+1]].cell.back().pressure();
            if (hit[j] < 0 && p <= 0.83*p0)
                hit[j] = time + step * (previous[j]-0.83*p0) / (previous[j]-p);
            previous[j] = p;
        }
        time += step;
    }
    State stock = main.stock();
    double heat = main.heat;
    double local_m = 0, local_e = 0;
    for (const auto &arm: arms) {
        State remaining = arm.stock();
        stock = stock + remaining;
        State start = remaining - arm.admitted;
        heat += arm.heat;
        start.e -= arm.heat;
        local_m = std::max(local_m, std::abs(start.rho/(rho0*area*y)-1));
        local_e = std::max(local_e, std::abs(start.e/(2.5*p0*area*y)-1));
    }
    std::cout << nominal << ',' << y << ',' << n << ',' << time << ',' << choked << ',' << cfl;
    for (double t: hit) std::cout << ',' << t;
    std::cout << ',' << stock.rho << ',' << -main.admitted.rho << ',' << stock.e << ','
              << -main.admitted.e << ',' << local_m << ',' << local_e;
    if (h > 0) std::cout << ',' << h << ',' << heat;
    std::cout << '\n';
}

int main(int argc, char **argv) {
    double h = 0;
    if (argc == 2 && std::string_view(argv[1]) == "25") h = 25;
    else if (argc == 2 && std::string_view(argv[1]) == "100") h = 100;
    else if (argc != 1) {
        std::cerr << "usage: banc [25|100]\n";
        return 2;
    }
    std::cout << std::setprecision(15)
              << "N,Y_m,n,t_s,sonique_s,CFL,t3_s,t4_s,t5_s,t6_s,m_kg,rejet_kg,E_J,rejet_J,"
                 "defaut_m_bras,defaut_E_bras";
    if (h > 0) std::cout << ",h_W_m2K,chaleur_J";
    std::cout << '\n';
    for (int n: {220,440,880}) {
        for (double y: {0.,1.5,5.5}) {
            simulate(n, 0.07, 7.4, y, h);
            simulate(n, 0.24, 13.5, y, h);
            simulate(n, 0.40, 17.4, y, h);
            simulate(n, 1, 27.6, y, h);
        }
    }
}
