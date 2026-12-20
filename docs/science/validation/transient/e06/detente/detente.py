"""Détente centrée de gaz parfait. Référence analytique limitée au premier trajet."""

from dataclasses import asdict, dataclass
import json
from math import expm1, fsum, isfinite, log, pi, sqrt


def require(ok, message):
    if not ok:
        raise ValueError(message)


@dataclass(frozen=True)
class State:
    pressure_pa: float
    density_kg_m3: float
    temperature_k: float
    outward_m_s: float
    sound_m_s: float


@dataclass(frozen=True)
class Fan:
    """Tube homogène à section constante, ouverture totale instantanée à x = 0."""

    length_m: float
    diameter_m: float
    pressure_pa: float
    temperature_k: float
    r_j_kg_k: float
    gamma: float
    back_pa: float

    def __post_init__(self):
        require(all(type(v) in (float, int) and isfinite(v) and v > 0
                    for v in asdict(self).values()), "donnée non positive ou non finie")
        require(1.1 <= self.gamma <= 5 / 3, "gamma hors de la plage de ce témoin")
        require(self.back_pa < self.pressure_pa, "la pression extérieure doit être inférieure")
        require(all(isfinite(v) and v > 0 for v in
                    (self.area, self.c0, self.rho0, self.horizon, self.critical_pa)),
                "échelles physiques non représentables")
        require(self.exit_ratio < 1., "détente non résolue en précision machine")

    @property
    def area(self):
        return pi * (self.diameter_m / 2)**2

    @property
    def k(self):
        return 2 / (self.gamma - 1)

    @property
    def c0(self):
        return sqrt(self.gamma * self.r_j_kg_k * self.temperature_k)

    @property
    def rho0(self):
        return self.pressure_pa / (self.r_j_kg_k * self.temperature_k)

    @property
    def horizon(self):
        return self.length_m / self.c0

    @property
    def critical_pa(self):
        return self.pressure_pa * (self.k / (self.k + 1))**(self.k + 2)

    @property
    def choked(self):
        return self.back_pa <= self.critical_pa

    @property
    def exit_ratio(self):
        if self.choked:
            return self.k / (self.k + 1)
        return (self.back_pa / self.pressure_pa)**(1 / (self.k + 2))

    @property
    def tail_m_s(self):
        if self.choked:
            return 0.
        return self.c0 * ((self.k + 1) * self.exit_ratio - self.k)

    def state(self, x, t):
        """x en m depuis la sortie vers le fond. À t = 0, état avant ouverture."""
        require(0 <= x <= self.length_m and 0 <= t <= self.horizon,
                "position hors du tube ou temps hors du premier trajet")
        if t == 0 or x >= self.c0 * t:
            return State(self.pressure_pa, self.rho0, self.temperature_k, 0., self.c0)
        if x <= self.tail_m_s * t:
            y = self.exit_ratio
            speed = self.c0 * y if self.choked else self.k * self.c0 * (1 - y)
            pressure = max(self.back_pa, self.critical_pa)
        else:
            y = (self.k + x / (t * self.c0)) / (self.k + 1)
            speed = self.k * self.c0 * (1 - y)
            pressure = self.pressure_pa * y**(self.k + 2)
        return State(pressure, self.rho0 * y**self.k, self.temperature_k * y*y,
                     speed, self.c0 * y)

    def first(self, x, pressure_pa):
        """Premier instant de p ≤ seuil, ou None si non atteint avant réflexion."""
        require(0 <= x <= self.length_m and 0 < pressure_pa <= self.pressure_pa,
                "position ou seuil hors domaine")
        if pressure_pa == self.pressure_pa:
            return 0.
        if pressure_pa < max(self.back_pa, self.critical_pa):
            return None
        if x == 0:
            return 0.  # Limite à droite juste après l'ouverture.
        last = self.state(x, self.horizon).pressure_pa
        if pressure_pa < last:
            return None
        if pressure_pa == max(self.back_pa, self.critical_pa):
            if self.choked:
                return None
            wave = self.tail_m_s
        elif pressure_pa == last:
            return self.horizon
        else:
            y = (pressure_pa / self.pressure_pa)**(1 / (self.k + 2))
            wave = self.c0 * ((self.k + 1) * y - self.k)
        require(wave > 0, "niveau non résolu en précision machine")
        return min(x / wave, self.horizon)

    def balance(self, t):
        """Intégrales spatiales, flux sortants et résidus, avec u orienté vers la sortie."""
        require(0 <= t <= self.horizon, "temps hors du premier trajet")
        k, c, a = self.k, self.c0, self.area
        p, rho, g = self.pressure_pa, self.rho0, self.gamma
        y = self.exit_ratio
        plateau = self.tail_m_s * t
        rest = self.length_m - c * t

        def moment(n):
            # Intégrale de (c/c₀)^n sur la partie perturbée, plateau inclus.
            return plateau * y**n - t * c * (k + 1) * expm1((n + 1) * log(y)) / (n + 1)

        def velocity_moment(power):
            # Éviter la soustraction de moments voisins pour les faibles détentes.
            # Intégrale de s^power (1−s)^k de 0 à d = 1−y, par série binomiale.
            d = 1 - y
            terms = [1.]
            for j in range(1, 49):
                terms.append(terms[-1] * d * (j - 1 - k) / j)
            fan = d**(power+1) * fsum(v / (j+power+1) for j, v in enumerate(terms))
            return plateau * y**k * d**power + t * c * (k+1) * fan

        mass = a * rho * (rest + moment(k))
        momentum = a * rho * k * c * velocity_moment(1)
        internal = a * p * (rest + moment(k+2)) / (g - 1)
        kinetic = a * rho * (k * c)**2 * velocity_moment(2) / 2
        energy = internal + kinetic
        exit_state = self.state(0., self.horizon)
        v, pe = exit_state.outward_m_s, exit_state.pressure_pa
        rate = a * exit_state.density_kg_m3 * v
        power = rate * (g * self.r_j_kg_k * exit_state.temperature_k / (g - 1) + v*v / 2)
        impulse = t * (a * (p - pe) - rate * v)
        initial_mass = a * rho * self.length_m
        initial_energy = a * p * self.length_m / (g - 1)
        result = dict(time_s=t, mass_kg=mass, outward_momentum_kg_m_s=momentum,
                      internal_j=internal, kinetic_j=kinetic, energy_j=energy,
                      released_kg=t*rate, released_j=t*power, net_impulse_n_s=impulse,
                      residual_kg=mass-initial_mass+t*rate,
                      residual_kg_m_s=momentum-impulse,
                      residual_j=energy-initial_energy+t*power)
        require(all(isfinite(v) for v in result.values()) and mass > 0 and energy > 0,
                "bilan non représentable")
        return result


def nitrogen(pressure_pa=5.13e6):
    """Illustration aux dimensions de l'essai N₂, avec hypothèses idéales fixées."""
    return Fan(61.654, 0.0408, pressure_pa, 283.15, 8.31446261815324 / 0.0280134, 1.4, 1e5)


def reference():
    case = nitrogen()
    return dict(schema="gazflow-e06-detente/v1", inputs=asdict(case), choked=case.choked,
                critical_pa=case.critical_pa, sound_m_s=case.c0, horizon_s=case.horizon,
                exit_after_opening=asdict(case.state(0., case.horizon)),
                balances=[case.balance(case.horizon * f) for f in (0., .25, .5, .75, 1.)])


if __name__ == "__main__":
    print(json.dumps(reference(), indent=2, allow_nan=False))
