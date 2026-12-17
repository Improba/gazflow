"""Small synthetic witnesses only, no GasLib files needed."""
from unittest import TestCase
from reference40 import Map, RT, station, check_point, STATION


class Station(TestCase):
    def setUp(self):
        # H = 20 kJ/kg, eta = 0.8, chemical input = twice mechanical power.
        # m_f = 2*25*(10 - m_f)/50000, hence m_f = 10/1001 kg/s.
        self.maps = Map(10., (20., 0., 0.), (.8, 0., 0.), (0., 2., 0.),
                        800., (25., 0., 0.), (10., 0., 0.))
        fuel = 10/1001
        self.pressure = 5e6*(1 + 20000*(3/13)/RT)**(13/3)
        self.row = dict(margins={"source_3/min_pa": [5e6-101325, 3600.],
                                "innode_4/min_pa": [self.pressure-101325, 3600.]},
                        balance={"stations": {STATION: {
                            "fuel_kg_s": {"min": {"time_s": 3600., "value": fuel}},
                            "outlet_kg_s": {"max": {"time_s": 3600., "value": 10.-fuel}},
                        }}})

    def test_closed_form(self):
        p, fuel, delivered, _ = station(self.maps, 5e6)
        self.assertAlmostEqual(p, self.pressure, places=7)
        self.assertAlmostEqual(fuel, 10/1001, places=12)
        self.assertAlmostEqual(delivered, 10-10/1001, places=12)
        check_point(self.row, "min", self.maps)

    def test_reject_different_times_even_if_values_match(self):
        self.row["margins"]["innode_4/min_pa"][1] = 3900.
        with self.assertRaises(ValueError):
            check_point(self.row, "min", self.maps)

    def test_pressure_threshold(self):
        self.row["margins"]["innode_4/min_pa"][0] += 1.1
        with self.assertRaises(ValueError):
            check_point(self.row, "min", self.maps)

    def test_reject_omitted_fuel_at_suction(self):
        self.row["balance"]["stations"][STATION]["outlet_kg_s"]["max"]["value"] = 10.
        with self.assertRaises(ValueError):
            check_point(self.row, "min", self.maps)

    def test_reject_beyond_map_or_power(self):
        for changes in [dict(surge=(19.,0.,0.)), dict(choke=(21.,0.,0.)),
                        dict(eta=(1.1,0.,0.)), dict(pmax=200.)]:
            with self.assertRaises(ValueError):
                station(self.maps._replace(**changes), 5e6)

    def test_interval_includes_interior_extremum(self):
        from reference40 import envelope
        cert = envelope(self.maps, 4e6, 6e6)
        self.assertAlmostEqual(cert["reserve_kw_at_least"], 550.)
        # A choke curve with an interior maximum above H, both ends below.
        bad = self.maps._replace(choke=(-69., 600., -1000.))
        with self.assertRaises(ValueError):
            envelope(bad, 4e6, 6e6)
