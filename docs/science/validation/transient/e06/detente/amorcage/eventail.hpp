// Ce complément est inclus après Tube, avant main, sans modifier tube.cpp sur disque.
struct Fan {
    const Gas& gas;
    Vec rest, outlet;
    double head;

    Fan(const Gas& law, Vec initial)
        : gas(law), rest(initial), outlet(sonic(rest, gas)), head(gas(rest[0],rest[2]).c) {}

    // Primitive spatiale xU - tF. Dans le repère du rayon x/t la vitesse
    // initiale vaut -x/t et l'état recherché est sonique.
    Vec integral(double x, double time) const {
        Vec w = rest;
        if (x == 0) w = outlet;
        else if (x/time < head) {
            double ray = x/time;
            w = sonic({rest[0], -ray, rest[2]}, gas);
            w[1] += ray;
        }
        Face z = face(w, gas);
        return x*z.u - time*z.flux;
    }

    void project(Field& u, const vector<double>& edges, double time) const {
        check(time > 0 && head*time < edges.back(), "temps hors premier trajet");
        Vec left = integral(0, time);
        Vec base = face(rest, gas).u;
        for (size_t i = 0; i < u.size(); ++i) {
            double x = edges[i], y = edges[i+1];
            if (x >= head*time) {
                u[i] = base;
                continue;
            }
            Vec right = integral(y, time);
            u[i] = (1/(y-x))*(right-left);
            primitive(u[i], gas);
            left = right;
        }
    }
};

void projection(const Gas& gas) {
    Vec rest{read_number(), 0, read_number()};
    double time = read_number();
    int n = count(1, 8192);
    vector<double> edges(n+1);
    for (int i = 1; i <= n; ++i) {
        edges[i] = read_number();
        check(edges[i] > edges[i-1], "faces non croissantes");
    }
    Field u(n);
    Fan(gas,rest).project(u, edges, time);
    for (Vec cell: u) for (double z: cell) emit(z);
}

struct Probe : Tube {
    using Tube::Tube;

    // Lire la pression réellement évaluée par fluxes, y compris au prédicteur.
    double stage_pressure(const Field& u, Field& flux) {
        // Réinitialiser le minimum à +inf pour accepter aussi une surpression.
        min_exit = HUGE_VAL;
        fluxes(u, flux);
        return min_exit;
    }

    void observe() {
        int widths = count(0, 8192);
        check(!widths || !f, "similitude incompatible avec le frottement");
        int sensors = count(1, 200);
        vector<pair<int, double>> locations;
        for (int k = 0; k < sensors; ++k) {
            double x = read_number();
            check(center[0] <= x && x <= center.back(), "position du capteur");
            int j = min(n-1, int(upper_bound(center.begin(),center.end(),x)-center.begin()));
            locations.emplace_back(j,(x-center[j-1])/(center[j]-center[j-1]));
        }
        int samples = count(0, 32);
        vector<double> requested(samples);
        double previous = 0;
        for (double& time: requested) {
            time = read_number();
            check(previous < time && time <= end, "instants des profils");
            previous = time;
        }
        Fan fan(gas,rest);
        double c0 = fan.head;
        check(end*c0 < length, "réflexion possible");
        check(widths*dx[0] < end*c0, "relais hors horizon");
        int steps = int(ceil(end*2*c0/(dx[0]*cfl)));
        double dt = end/steps;
        int start = int(ceil(widths*dx[0]/(dt*c0)));
        check(start < steps, "aucun pas après relais");
        Field u(n,face(rest,gas).u), stage(n), a(n+1), b(n+1);
        Vec initial = total(u), boundary{}, wall{};
        auto p = [&](int j) {
            Vec z = primitive(u[j], gas);
            return gas(z[0],z[2]).p;
        };
        vector<double> edges(n+1);
        for (int i = 0; i < n; ++i) edges[i+1] = edges[i]+dx[i];
        double ps = gas(fan.outlet[0],fan.outlet[2]).p;
        size_t sample = 0;
        vector<double> profiles;
        emit(steps);
        emit(start);
        for (int k = 0; k <= steps; ++k) {
            double time = k == steps ? end : k*dt;
            if (k && k <= start) {
                fan.project(u, edges, time);
                boundary = time*(face(fan.outlet,gas).flux-face(rest,gas).flux);
            }
            while (sample < requested.size() && time >= requested[sample]) {
                profiles.push_back(k);
                for (Vec z: u) for (double x: z) profiles.push_back(x);
                ++sample;
            }
            for (auto [j,t]: locations) emit((1-t)*p(j-1)+t*p(j));
            if (k == steps) break;
            if (k < start) {
                emit(ps);
                emit(ps);
                continue;
            }
            wall[1] += brake(u,dt/2);
            emit(stage_pressure(u,a));
            for (int i = 0; i < n; ++i) stage[i] = u[i]+(dt/dx[i])*(a[i]-a[i+1]);
            emit(stage_pressure(stage,b));
            check(max_wave*dt/dx[0] <= cfl, "CFL dépassé");
            for (int i = 0; i <= n; ++i) a[i] = 0.5*(a[i]+b[i]);
            for (int i = 0; i < n; ++i) u[i] = u[i]+(dt/dx[i])*(a[i]-a[i+1]);
            boundary = boundary+dt*(a[0]-a[n]);
            wall[1] += brake(u,dt/2);
        }
        for (auto z: u) primitive(z,gas);
        emit(max_wave*dt/dx[0]);
        Vec out = sonic(primitive(u.front(),gas),gas);
        emit(gas(out[0],out[2]).p);
        for (double x: profiles) emit(x);
        for (Vec term: {initial,total(u),boundary,wall}) for (double x: term) emit(x);
    }
};
