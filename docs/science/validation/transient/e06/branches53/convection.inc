// Extension du banc à paroi fixe. Unités SI, références dans protocole.md.
constexpr double mu_air = 1.802e-5, k_air = 0.02476;
constexpr double pr_air = mu_air * (287 * 1.4 / 0.4) / k_air;

double coefficient(double re, bool heating) {
    constexpr double low = 3.66;
    if (re <= 2300) return low * k_air / D;
    const double factor = heating ? std::pow(pr_air, 0.4) : std::pow(pr_air, 0.3);
    const double high = 0.023 * std::pow(std::max(re, 3000.), 0.8) * factor;
    const double nu = re >= 3000 ? high : low + (high-low) * ((re-2300)/700);
    return nu * k_air / D;
}

// Valeurs calculées séparément. Échouer avant la première simulation.
void check_coefficient() {
    auto check = [](double re, bool heating, double expected) {
        if (!(std::abs(coefficient(re, heating) - expected) < 1e-9))
            throw std::runtime_error("coefficient thermique");
    };
    check(0, true, 3.283391304348);
    check(2300, false, 3.283391304348);
    check(2650, true, 7.147465301010);
    check(3000, false, 11.361943473243);
    check(100000, true, 182.033378364954);
    check(100000, false, 187.825961413321);
}

struct Exchange {
    double max_re = 0, max_h = 0;
    std::array<double, 4> magnitude{};

    void record(double re, double h, double joules) {
        max_re = std::max(max_re, re);
        max_h = std::max(max_h, h);
        int bin = re < 2300 ? 0 : re < 3000 ? 1 : re < 10000 ? 2 : 3;
        magnitude[bin] += std::abs(joules);
    }

    void merge(const Exchange &part) {
        max_re = std::max(max_re, part.max_re);
        max_h = std::max(max_h, part.max_h);
        for (size_t i = 0; i < magnitude.size(); ++i)
            magnitude[i] += part.magnitude[i];
    }

    void print() const {
        std::cout << ',' << max_re << ',' << max_h;
        for (double value : magnitude) std::cout << ',' << value;
    }
};
