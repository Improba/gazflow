// Couronne cylindrique par volume de gaz. Écarts à la température initiale.
struct Steel {
    static constexpr double k = 15., capacity = 8000.*500., thickness = 0.00375;
    int m;
    double dr, radius;
    vector<double> c, conductance, theta, length;
    double lowest = 0, highest = 0;

    Steel(int layers, double diameter, const vector<double>& dx)
        : m(layers), dr(thickness/max(m,1)), radius(diameter/2),
          c(m), conductance(m), theta(dx.size()*m,0.), length(dx) {
        for (int j=0; j<m; ++j) {
            double left = radius+j*dr;
            c[j] = capacity*dr*(2*left+dr)/(radius*radius);
            if (j+1<m) conductance[j] = 2*k*(left+dr)/(dr*radius*radius);
        }
    }

    // Le flux sortant du métal est entrant dans le gaz.
    double step(size_t i, double tau, double h, double recovery) {
        double* z = theta.data()+m*i;
        double inner = (2/radius)*h/(1+h*dr/(2*k));
        double energy = tau*inner*(283.15+z[0]-recovery);
        double incoming = -energy;
        for (int j=0; j<m; ++j) {
            double outgoing = j+1<m ? tau*conductance[j]*(z[j]-z[j+1]) : 0.;
            double left = j ? conductance[j-1] : inner;
            check(tau*(left+conductance[j]) < c[j], "pas radial instable");
            z[j] += (incoming-outgoing)/c[j];
            incoming = outgoing;
        }
        lowest = min(lowest,z[0]);
        highest = max(highest,z[0]);
        return energy;
    }

    void report() const {
        double delta = 0;
        for (size_t i=0; i<length.size(); ++i)
            for (int j=0; j<m; ++j) delta += length[i]*c[j]*theta[i*m+j];
        emit(delta);
        emit(lowest);
        emit(highest);
    }
};
