// L'en-tête temporaire reprend Gas, Face, primitive et sonic de paroi_reelle.
#include "euler.hpp"
#include "transfert.hpp"

constexpr double D = .0408, A = 3.141592653589793*D*D/4;
constexpr int frames = 120;

double pressure(Vec w, const Gas& gas) { return gas(w[0], w[2]).p; }

void controls(const Gas& gas, Vec rest) {
    Transport table(gas);
    array<double,6> errors{};
    for (int i = 0; i < gas.nr*gas.ne; ++i) {
        double r = read_number(), e = read_number();
        auto [p, c] = gas(r,e);
        auto [t, mu, cp, pr] = table.at(r,e);
        int j = 0;
        for (double value : {p,c,t,mu,cp,pr}) {
            double gap = abs(value/read_number()-1);
            check(gap < (j<2 ? 1e-5 : .005), "écart de table");
            errors[j] = max(errors[j],gap);
            ++j;
        }
    }
    for (double x : errors) emit(x);
    auto lip = sonic(rest,gas);
    emit(pressure(lip,gas));
    emit(-lip[0]*lip[1]);
}

struct Tap {
    int i;
    double weight;

    Tap(double x, double dx, int n) {
        // Prolongement constant au bord uniquement pour les capteurs.
        double pos = clamp(x/dx-.5, 0., double(n-1));
        i = min(int(pos), n-2);
        weight = pos-i;
    }

    Vec at(const Field& w) const { return (1-weight)*w[i]+weight*w[i+1]; }
    void remove(Field& net, Vec value) const {
        net[i] = net[i]-(1-weight)*value;
        net[i+1] = net[i+1]-weight*value;
    }
};

struct Pipe {
    const Gas& gas;
    int n = count(4,2048);
    double length = read_number(), dx = length/n;
    vector<double> widths;
    Exchange law;
    Field u, stage, w, slope, net;
    Vec input{}, closed{}, ports{}, wall{};
    double min_exit = 1e9, wave = 0;

    Pipe(const Gas& g, Vec rest)
        : gas(g), widths(n,dx), law(g,D,widths), u(n,face(rest,g).u),
          stage(n), w(n), slope(n), net(n) {
        check(length >= 2 && length <= 125, "longueur hors domaine");
    }

    void source(double half) {
        wall = wall + A*law.source(u,half,widths,D);
    }

    void prepare(bool predictor) {
        for (int i = 0; i < n; ++i) {
            w[i] = primitive(predictor ? u[i] : stage[i],gas);
            check(abs(w[i][1]) < gas(w[i][0],w[i][2]).c, "maille non subsonique");
        }
        for (int i = 1; i < n-1; ++i) {
            for (int k = 0; k < 3; ++k) {
                double a = w[i][k]-w[i-1][k], b = w[i+1][k]-w[i][k];
                slope[i][k] = a*b > 0 ? .5*copysign(min(abs(a),abs(b)),a) : 0.;
            }
        }
    }

    Vec rusanov(Vec left, Vec right) {
        auto l = face(left,gas), r = face(right,gas);
        double speed = max(l.wave, r.wave);
        wave = max(wave, speed);
        return .5*(l.flux+r.flux-speed*(r.u-l.u));
    }

    Vec lip() {
        Vec z = sonic(w.front(),gas);
        min_exit = min(min_exit,pressure(z,gas));
        wave = max(wave,-2*z[1]);
        return face(z,gas).flux;
    }

    void balances(Vec left, double half) {
        input = input+(A*half)*left;
        for (int i = 1; i < n; ++i) {
            Vec right = rusanov(w[i-1]+slope[i-1],w[i]-slope[i]);
            net[i-1] = left-right;
            left = right;
        }
        Vec mirror = w.back();
        mirror[1] *= -1;
        Vec right = rusanov(w.back(),mirror);
        net.back() = left-right;
        closed = closed+(A*half)*right;
    }

    void advance(bool predictor, double dt) {
        for (int i = 0; i < n; ++i) {
            if (predictor) stage[i] = u[i]+(dt/dx)*net[i];
            else u[i] = .5*(u[i]+stage[i]+(dt/dx)*net[i]);
        }
    }

    void report() const {
        Vec stock{};
        for (auto x : u) stock = stock + (A*dx)*x;
        emit(n);
        for (auto term : {stock,input,closed,ports,wall}) for (double x : term) emit(x);
        law.report();
    }
};

void solve(const Gas& gas, Vec rest) {
    const bool friction_on = count(0,1);
    const double end = read_number();
    check(end >= .01 && end <= .35, "durée");
    int arms = count(0,20);
    vector<Pipe> pipes;
    pipes.reserve(arms+1);
    vector<Tap> positions, sensors;
    double dx = 1e9;
    for (int i = 0; i <= arms; ++i) {
        pipes.emplace_back(gas,rest);
        dx = min(dx,pipes.back().dx);
        if (i) {
            positions.emplace_back(read_number(),pipes[0].dx,pipes[0].n);
            check(positions.back().i >= 1 && positions.back().i+2 < pipes[0].n &&
                  (i == 1 || positions.back().i > positions[i-2].i+1), "tés voisins ou au bord");
        }
    }
    Pipe& main = pipes.front();
    int probes = count(0,16);
    for (int j = 0; j < probes; ++j)
        sensors.emplace_back(read_number(), main.dx, main.n);

    // Trois faces par maille de té au plus, au lieu de deux.
    double c0 = gas(rest[0],rest[2]).c;
    int stride = int(ceil(end*3*c0/(frames*.45*dx)));
    double dt = end/(frames*stride), cfl = 0;
    emit(frames*stride);
    for (int k = 0; k <= frames*stride; ++k) {
        if (k % stride == 0) {
            Vec z = sonic(primitive(main.u.front(),gas),gas);
            emit(pressure(z,gas));
            emit(-A*z[0]*z[1]);
            emit(-main.input[0]);
            for (auto& pipe : pipes) emit(pressure(primitive(pipe.u.back(),gas),gas));
            for (const auto& tap : sensors) {
                double p = pressure(primitive(main.u[tap.i],gas),gas);
                double q = pressure(primitive(main.u[tap.i+1],gas),gas);
                emit((1-tap.weight)*p+tap.weight*q);
            }
        }
        if (k == frames*stride) break;
        if (friction_on) for (auto& pipe : pipes) pipe.source(.5*dt);
        for (bool predictor : {true,false}) {
            for (auto& pipe : pipes) pipe.prepare(predictor);
            main.balances(main.lip(),.5*dt);
            for (int j = 0; j < arms; ++j) {
                Pipe& branch = pipes[j+1];
                Vec port = positions[j].at(main.w);
                port[1] = 0;  // orifice normal au tronc, énergie interne inchangée
                Vec lateral = branch.rusanov(port,branch.w[0]);
                branch.balances(lateral,.5*dt);
                main.wave = max(main.wave,branch.wave);
                lateral[1] = 0;  // réaction transversale du raccord
                positions[j].remove(main.net,lateral);
                main.ports = main.ports+(.5*A*dt)*lateral;
            }
            for (auto& pipe : pipes) {
                cfl = max(cfl, pipe.wave*dt/pipe.dx*((&pipe==&main && arms) ? 1.5 : 1.));
                check(cfl <= .45, "CFL");
                pipe.advance(predictor,dt);
            }
        }
        if (friction_on) for (auto& pipe : pipes) pipe.source(.5*dt);
    }
    emit(cfl);
    emit(main.min_exit);
    for (auto& pipe : pipes) {
        pipe.prepare(true);
        pipe.report();
    }
}

int main(int argc, char **argv) try {
    check(argc == 2, "mode de calcul");
    Gas gas;
    check(gas.nr == 64 && gas.ne == 128, "dimensions HEOS");
    Vec rest{read_number(),0,read_number()};
    check(abs(pressure(rest,gas)-5130000.) < 1., "état initial");
    string mode = argv[1];
    if (mode == "check") controls(gas,rest);
    else if (mode == "solve") solve(gas,rest);
    else throw runtime_error("mode inconnu");
    check(fgetc(stdin)==EOF, "entrée surnuméraire");
} catch (const exception& error) {
    fprintf(stderr,"%s\n",error.what());
    return 1;
}
