"""Contrôles légers R04 sans réseau ni export réel."""
from copy import deepcopy
from unittest import TestCase
from xml.etree import ElementTree as ET

import r04_station40 as r
from reference40 import Map, RT


class Compression(TestCase):
    def test_operator_speed_units_and_order_of_coefficients(self):
        xml = ET.fromstring("""
            <station><turboCompressor id="compressor_4" drive="drive_4">
            <speedMin unit="per_min" value="5760"/><speedMax unit="per_min" value="11600"/>
            </turboCompressor><gasTurbine id="drive_4"/>
            <configuration nrOfSerialStages="1" confId="config_1">
            <stage nrOfParallelUnits="1" stageNr="1"><compressor nominalSpeed="7000" id="compressor_4"/>
            </stage></configuration></station>""")
        compressor = {"id": r.MACHINE, "kind": "turbo", "drive_id": r.DRIVE,
                      "speed_bounds_per_s": {"min": 96., "max": 11600 / 60}}
        drive = {"id": r.DRIVE, "kind": "gas_turbine"}
        for field, name, size, offset in [("head", "n_isoline", 9, 0), ("efficiency", "eta_ad_isoline", 9, 10),
                                           ("surge", "surgeline", 3, 20), ("choke", "chokeline", 3, 30),
                                           ("energy_rate", "energy_rate_fun", 3, 40), ("max_power", "power_fun", 9, 50)]:
            row, source = (compressor, xml[0]) if offset < 40 else (drive, xml[1])
            row[field + "_coefficients"] = [offset + i for i in range(1, size + 1)]
            for i in range(1, size + 1):
                ET.SubElement(source, f"{name}_coeff_{i}", value=str(offset + i))
        stage = {"number": 1, "parallel_units": [{"compressor_id": r.MACHINE, "nominal_speed_per_s": 7000 / 60}]}
        equipment = {"compressors": [compressor], "drives": [drive],
                     "configurations": [{"id": "config_1", "stages": [stage]}]}
        r.active_map(equipment, xml)
        for part, field in (("compressors", "head_coefficients"), ("drives", "max_power_coefficients")):
            changed = deepcopy(equipment)
            changed[part][0][field].reverse()
            with self.assertRaisesRegex(ValueError, "Coefficients"):
                r.active_map(changed, xml)
        xml[0][0].set("unit", "per_s")
        with self.assertRaisesRegex(ValueError, "Unité"):
            r.active_map(equipment, xml)

    def setUp(self):
        # Gas drive input = twice shaft power. H/eta = 25 kJ/kg.
        # Solve f=0.001*(10-f) analytically.
        self.maps = Map(10., (20., 0., 0.), (.8, 0., 0.), (0., 2., 0.), 800.,
                        (25., 0., 0.), (10., 0., 0.))
        fuel = 10 / 1001
        delivered = 10 - fuel
        power = 25000 * delivered
        temperature = 288.15 + 25000 * 288.15 * 3 / (RT * 13)
        self.point = r.operating_point(self.maps, 5e6)
        self.station = {
            "machines": [{"stage": 1, "inlet_temperature_k": 288.15, "inlet_volume_flow_m3_s": delivered * RT / 5e6,
                          "head_j_kg": 20000, "adiabatic_efficiency": .8,
                          "discharge_temperature_k": temperature, "shaft_power_w": power}],
            "drives": [{"shaft_power_w": power, "input_power_w": 2 * power, "maximum_shaft_power_w": 800000,
                        "net_calorific_value_j_kg": 50000000, "electrical_input_w": 0., "fuel_kg_s": fuel}],
            "discharge_temperature_k": temperature,
        }

    def test_exact_work_and_envelope(self):
        self.assertEqual(self.point["work"], 25000)
        self.assertEqual(self.point["surge"], 5000)
        self.assertEqual(self.point["choke"], 10000)
        self.assertAlmostEqual(self.point["reserve"], 800000 - 25000 * (10 - 10 / 1001))
        r.verify_machine(self.station, self.point, self.maps)

    def test_units_normal_conditions_and_wrong_power(self):
        for part, key, wrong in [("machines", "inlet_volume_flow_m3_s", self.point["delivered"] / .785),
                                 ("machines", "head_j_kg", 20.), ("machines", "inlet_temperature_k", 273.15),
                                 ("drives", "input_power_w", self.point["chemical"] / 1000),
                                 ("drives", "shaft_power_w", self.point["shaft"] + 1.),
                                 ("drives", "fuel_kg_s", 0.)]:
            data = deepcopy(self.station)
            data[part][0][key] = wrong
            with self.subTest(key=key), self.assertRaises(r.Discrepancy):
                r.verify_machine(data, self.point, self.maps)

    def test_bypass_in_reverse_still_needs_both_ports_and_zero_fuel(self):
        edge = {"from": "a", "to": "b", "id": "test", "mass_flow_bounds_kg_s": {"min": -8., "max": 8.}}
        s = {"mode": "bypass", "active_equation": "bypass_pressure", "bypass_characteristic": "gas_lib_open_valve",
             "configuration_id": None, "setpoint": None, "fuel_node_id": None, "m_in_kg_s": -3., "m_out_kg_s": -3.,
             "fuel_kg_s": 0., "recycle_kg_s": 0., "machines": [], "drives": [], "active_limits": [],
             "violated_limits": [], "max_normalized_residual": 0.,
             "margins": [{"equation": eq + "_inlet_flow", "unit": "kilogram_per_second", "value_si": value,
                          "scale_si": 3., "subject": None} for eq, value in [("minimum", 5.), ("maximum", 11.)]]}
        step = {"pressure_pa_abs": {"a": 5e6, "b": 5e6}, "compressor_stations": {"test": s}}
        for port in ("inlet", "outlet"):
            step[port + "_mass_flow_kg_s"] = {"test": -3.}
            step[port + "_normal_flow_m3_s"] = {"test": -3. / .785}
        r.verify_ports(step, edge, None)
        for key, wrong in (("mode", "compression"), ("fuel_kg_s", .2), ("m_out_kg_s", 3.),
                           ("active_limits", s["margins"]), ("margins", s["margins"] * 2)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                r.verify_ports(dict(step, compressor_stations={"test": dict(s, **{key: wrong})}), edge, None)

    def test_margin_rejects_wrong_side_subject_and_unit(self):
        expected = {"surge": (5000, "joule_per_kilogram", r.MACHINE)}
        row = dict(equation="surge", unit="joule_per_kilogram", value_si=5000, scale_si=100000, subject=r.MACHINE)
        s = {"violated_limits": [], "active_limits": [], "margins": [row]}
        r.verify_margins(s, expected)
        for key, wrong in (("equation", "choke"), ("unit", "pascal"), ("subject", r.DRIVE),
                           ("value_si", -5000), ("value_si", 5001), ("scale_si", 0)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                r.verify_margins(dict(s, margins=[dict(row, **{key: wrong})]), expected)

    def test_summary_rejects_wrong_minimum_time_or_count(self):
        rows = {(r.STATION, "maximum_power"): (r.STATION, 100., 300., 200., "watt", r.DRIVE)}
        row = dict(equation="maximum_power", unit="watt", subject=r.DRIVE, min_si=100., scale_si=200., time_s=300.,
                   configuration_id="config_1", observed_steps=2, active_steps=0, violated_steps=0, first_violation_s=None)
        r.verify_summary(rows, {"margins": [row]}, 2)
        for key, wrong in (("time_s", 600.), ("min_si", 101.), ("observed_steps", 1), ("active_steps", 1)):
            with self.subTest(key=key), self.assertRaises(r.Discrepancy):
                r.verify_summary(rows, {"margins": [dict(row, **{key: wrong})]}, 2)
