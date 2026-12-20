// Banc autonome en SI. Échange local de doubles natifs avec l'étude Python.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdio>
#include <stdexcept>
#include <string>
#include <vector>

using namespace std;
using Vec = array<double, 3>;
using Field = vector<Vec>;

void check(bool valid, const char* message) {
    if (!valid) throw runtime_error(message);
}

double read_number() {
    double x;
    check(fread(&x, sizeof x, 1, stdin) == 1 && isfinite(x), "entrée invalide");
    return x;
}

int count(int lo, int hi) {
    double x = read_number();
    check(lo <= x && x <= hi && trunc(x) == x, "dimension invalide");
    return int(x);
}

void emit(double x) {
    check(isfinite(x) && fwrite(&x, sizeof x, 1, stdout) == 1, "sortie invalide");
}

Vec operator+(Vec x, Vec y) {
    return {x[0]+y[0], x[1]+y[1], x[2]+y[2]};
}
Vec operator-(Vec x, Vec y) {
    return {x[0]-y[0], x[1]-y[1], x[2]-y[2]};
}
Vec operator*(double a, Vec x) {
    return {a*x[0], a*x[1], a*x[2]};
}

struct Gas {
    struct Props { double p, c; };
    int nr = count(0, 256), ne = count(0, 512);
    double r0 = read_number(), r1 = read_number(), e0 = read_number(), e1 = read_number();
    double sr = nr/(r1-r0), se = ne/(e1-e0);
    vector<array<double, 16>> coef;

    Gas() : coef(nr*ne) {
        check((nr == 0) == (ne == 0) && r1 > r0 && e1 > e0, "table invalide");
        for (auto& cell: coef) for (double& a: cell) a = read_number();
    }

    void domain(double r, double e) const {
        check(r >= r0 && r <= r1 && e >= e0 && e <= e1, "état hors table");
    }

    Props operator()(double r, double e) const {
        domain(r, e);
        if (!nr) return {0.4*r*e, sqrt(0.56*e)};  // contrôle en gaz parfait
        double x = (r-r0)*sr, y = (e-e0)*se;
        int i = min(int(x), nr-1), j = min(int(y), ne-1);
        x -= i;
        y -= j;
        auto& a = coef[i*ne+j];
        double b[4], d[4];
        for (int k = 0; k < 4; ++k) {
            int m = 4*k;
            b[k] = ((a[m+3]*y+a[m+2])*y+a[m+1])*y+a[m];
            d[k] = (3*a[m+3]*y+2*a[m+2])*y+a[m+1];
        }
        double p = ((b[3]*x+b[2])*x+b[1])*x+b[0];
        double pr = ((3*b[3]*x+2*b[2])*x+b[1])*sr;
        double pe = (((d[3]*x+d[2])*x+d[1])*x+d[0])*se;
        double c2 = pr + pe*p/(r*r);
        check(p > 0 && pe > 0 && c2 > 0 && isfinite(c2), "état non physique");
        return {p, sqrt(c2)};
    }
};

// Variables primitives (rho, v, e), conservatives (rho, rho*v, E).
Vec primitive(Vec u, const Gas& gas) {
    double v = u[1]/u[0], e = u[2]/u[0] - 0.5*v*v;
    gas.domain(u[0], e);
    return {u[0], v, e};
}

struct Face {
    Vec u, flux;
    double wave;
};

Face face(Vec w, const Gas& gas) {
    auto [r,v,e] = w;
    auto [p,c] = gas(r,e);
    double m = r*v, energy = r*(e+0.5*v*v);
    return {{r,m,energy}, {m,m*v+p,v*(energy+p)}, abs(v)+c};
}

// Isentrope locale paramétrée par log(rho). Détection de v+c=0 au sein du dernier pas.
Vec sonic(Vec w, const Gas& gas) {
    auto rhs = [&](Vec z) {
        auto [p,c] = gas(z[0],z[2]);
        return Vec{z[0], c, p/z[0]};
    };
    auto step = [&](double h) {
        Vec a = rhs(w), b = rhs(w+(0.5*h)*a), c = rhs(w+(0.5*h)*b), d = rhs(w+h*c);
        return w + (h/6)*(a + 2*(b+c) + d);
    };
    double sound = gas(w[0],w[2]).c;
    check(abs(w[1]) < sound, "cellule de sortie non subsonique");
    double pos = w[1]+sound;
    for (int n = 0; n < 128; ++n) {
        double left = 0, right = -0.02;
        Vec z = step(right);
        double neg = z[1]+gas(z[0],z[2]).c;
        if (neg > 0) {
            pos = neg;
            w = z;
            continue;
        }
        for (int i = 0; i < 16; ++i) {
            double h = left+(right-left)*pos/(pos-neg);
            z = step(h);
            auto [p,c] = gas(z[0],z[2]);
            double ray = z[1]+c;
            if (abs(ray) < 1e-9) {
                check(p > 1e5, "contre-pression incompatible");
                return {z[0], -c, z[2]};
            }
            if (ray > 0) {
                pos = ray;
                left = h;
            } else {
                neg = ray;
                right = h;
            }
        }
        break;
    }
    throw runtime_error("échec de la détente sonique");
}

struct Tube {
    const Gas& gas;
    int n = count(4, 8192);
    double f = read_number(), length = read_number(), diameter = read_number();
    double end = read_number(), cfl = read_number();
    Vec rest{read_number(), 0, read_number()};
    vector<double> dx, center;
    Field w, slope;
    double min_exit = gas(rest[0], rest[2]).p, max_wave = 0;

    explicit Tube(const Gas& law) : gas(law), dx(n), center(n), w(n), slope(n) {
        check(f >= 0 && f < 1 && length > 0 && diameter > 0 && end > 0 &&
              cfl > 0 && cfl <= 0.45, "paramètres du tube");
        double last = 0;
        for (int i = 0; i < n; ++i) {
            double s = double(i+1)/n, x = length*(s/4+0.75*s*s);
            dx[i] = x-last;
            center[i] = (last+x)/2;
            last = x;
        }
    }

    double brake(Field& u, double tau) const {
        if (!f) return 0;
        double impulse = 0;
        for (int i = 0; i < n; ++i) {
            double ratio = tau*f/(2*diameter)*abs(u[i][1]/u[i][0]);
            u[i][1] /= 1+ratio;
            impulse -= dx[i]*ratio*u[i][1];
        }
        return impulse;
    }

    void fluxes(const Field& u, Field& flux) {
        for (int i = 0; i < n; ++i) w[i] = primitive(u[i], gas);
        // Minmod. Aux extrémités, pente nulle.
        for (int i = 1; i < n-1; ++i) {
            for (int k = 0; k < 3; ++k) {
                double a = (w[i][k]-w[i-1][k])/(center[i]-center[i-1]);
                double b = (w[i+1][k]-w[i][k])/(center[i+1]-center[i]);
                slope[i][k] = a*b > 0 ? 0.5*dx[i]*copysign(min(abs(a),abs(b)),a) : 0.;
            }
        }
        Vec out = sonic(w.front(), gas);
        flux[0] = face(out, gas).flux;
        min_exit = min(min_exit, gas(out[0],out[2]).p);
        max_wave = max(max_wave, -2*out[1]);
        for (int i = 1; i < n; ++i) {
            Face l = face(w[i-1]+slope[i-1], gas), r = face(w[i]-slope[i], gas);
            double a = max(l.wave, r.wave);
            max_wave = max(max_wave, a);
            flux[i] = 0.5*(l.flux+r.flux-a*(r.u-l.u));
        }
        auto [r,v,e] = w.back();
        auto [p,c] = gas(r,e);
        max_wave = max(max_wave, abs(v)+c);
        flux[n] = {0, p+r*v*(v+abs(v)+c), 0};
    }

    Vec total(const Field& u) const {
        Vec sum{};
        for (int i = 0; i < n; ++i) sum = sum+dx[i]*u[i];
        return sum;
    }

    void solve() {
        int sensors = count(1, 200);
        vector<pair<int, double>> locations;
        for (int k = 0; k < sensors; ++k) {
            double x = read_number();
            check(center[0] <= x && x <= center.back(), "position du capteur");
            int j = min(n-1, int(upper_bound(center.begin(),center.end(),x)-center.begin()));
            locations.emplace_back(j,(x-center[j-1])/(center[j]-center[j-1]));
        }
        double c0 = gas(rest[0],rest[2]).c;
        check(end*c0 < length, "réflexion possible");
        int steps = int(ceil(end*2*c0/(dx[0]*cfl)));
        double dt = end/steps;
        Field u(n,face(rest,gas).u), stage(n), a(n+1), b(n+1);
        Vec initial = total(u), boundary{}, wall{};
        auto p = [&](int j) {
            Vec z = primitive(u[j], gas);
            return gas(z[0],z[2]).p;
        };
        emit(steps);
        for (int k = 0; k <= steps; ++k) {
            for (auto [j,t]: locations) emit((1-t)*p(j-1)+t*p(j));
            if (k == steps) break;
            wall[1] += brake(u,dt/2);
            fluxes(u,a);
            for (int i = 0; i < n; ++i) stage[i] = u[i]+(dt/dx[i])*(a[i]-a[i+1]);
            fluxes(stage,b);
            check(max_wave*dt/dx[0] <= cfl, "CFL dépassé");
            for (int i = 0; i <= n; ++i) a[i] = 0.5*(a[i]+b[i]);
            for (int i = 0; i < n; ++i) u[i] = u[i]+(dt/dx[i])*(a[i]-a[i+1]);
            boundary = boundary+dt*(a[0]-a[n]);
            wall[1] += brake(u,dt/2);
        }
        for (auto z: u) primitive(z,gas);
        emit(max_wave*dt/dx[0]);
        emit(min_exit);
        for (Vec term: {initial,total(u),boundary,wall}) for (double x: term) emit(x);
    }
};

int main(int argc, char** argv) try {
    check(argc == 2, "mode de calcul");
    Gas gas;
    string mode = argv[1];
    if (mode == "tube") {
        Tube(gas).solve();
    } else if (mode == "thermo") {
        int n = count(1, 1000000);
        for (int i = 0; i < n; ++i) {
            double r = read_number(), e = read_number();
            auto [p,c] = gas(r,e);
            emit(p);
            emit(c);
        }
    } else if (mode == "sonic") {
        Vec z = sonic({read_number(),read_number(),read_number()},gas);
        for (double x: z) emit(x);
        emit(gas(z[0],z[2]).p);
    } else throw runtime_error("mode inconnu");
    check(fgetc(stdin) == EOF, "entrée surnuméraire");
} catch (const exception& error) {
    fprintf(stderr,"%s\n",error.what());
    return 1;
}
