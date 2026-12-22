"""Contrôles des données publiées. RAMIFIE_TABLES active le rejeu C++."""
from copy import deepcopy
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

import campagne as study
import simuler as sim

CASE = sim.load(sim.HERE/"methane.json")
FOLDER = os.getenv("RAMIFIE_TABLES")


class Inputs(unittest.TestCase):
    def test_domain(self):
        sim.validate(CASE)
        for key, value in (("gas","air"), ("gas","Nitrogen+Methane"), ("layers",0), ("wall","free"),
                           ("pressure_pa_abs",5130000), ("cells_per_l",128.), ("duration_s",True),
                           ("duration_s",float("nan")), ("duration_s",0), ("duration_s",5)):
            with self.subTest(key=key,value=value), self.assertRaises(ValueError):
                sim.validate(dict(CASE, **{key:value}))

    def test_ports(self):
        for x,y in [(0,2), (23.12,2), (50,4), (7.5,0), (7.5,64), (7.5,False)]:
            case = deepcopy(CASE)
            case["right"]["branches"][0].update(position_m=x,length_m=y)
            with self.assertRaises(ValueError):
                sim.validate(case)

    def test_sensors(self):
        for values in ([1.,1.], [1.,0.], [1.,-1.], [1.,99.], [1.,None]):
            with self.assertRaises(ValueError):
                sim.validate(dict(CASE,left=dict(CASE["left"],sensors_m=values)))

    def test_duplicate(self):
        with TemporaryDirectory() as work:
            path = Path(work)/"case.json"
            path.write_text('{"gas":"Nitrogen","gas":"Methane"}')
            with self.assertRaisesRegex(ValueError,"répétée"):
                sim.load(path)


class Published(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.report = json.loads((sim.HERE/"resultats.json").read_bytes())

    def test_setup(self):
        r = self.report
        self.assertEqual(r["scenario"], CASE)
        for path, key in [("protocole.md","protocol_sha256"), ("complement.md","change_sha256"),
                          ("../tube49/mesures/mesures.json","observations_sha256")]:
            sim.sealed(sim.HERE/path, r[key])
        self.assertEqual(r["properties"].keys(), sim.TABLES.keys())
        for name, props in r["properties"].items():
            self.assertEqual(props["sha256"],sim.TABLES[name])
            for k,err in props["max_relative_errors"].items():
                self.assertLess(err,1e-5 if k in ("p","c") else .005)
            for unit in ("pa","kg_s"):
                self.assertLess(abs(props["sonic_"+unit]/props["sonic_reference_"+unit]-1),1e-5)

    def test_witness(self):
        rows = self.report["witnesses"]
        self.assertEqual([r["n"] for r in rows], list(study.GRIDS))
        gaps = [abs(r["free_error_kg"]) for r in rows]
        self.assertTrue(gaps[0]>gaps[1]>gaps[2])
        for r in rows:
            self.assertGreater(r["peak_abs_bar"],r["mae_bar"])
            self.assertLess(r["max_relative_residual"],1e-9)
            self.assertLessEqual(r["max_cfl"],.45)

    def test_conservation(self):
        rows = self.report["cases"]
        self.assertEqual([(r["n"],r["layers"]) for r in rows],study.CASES)
        for row in rows:
            totals = []
            for name in ("left","right"):
                side = row[name]
                pipes = side["pipes"]
                self.assertEqual(len(pipes),1+len(CASE[name]["branches"]))
                self.assertLessEqual(side["max_cfl"],.45)
                self.assertGreater(side["min_stage_lip_pa"],1e5)
                peak = sim.audit(pipes,self.report["properties"]["Methane"]["sound_m_s"])
                self.assertAlmostEqual(peak, side["max_relative_residual"], delta=1e-14)
                mass = sum(p["initial"][0] for p in pipes)
                totals.append(mass)
                self.assertAlmostEqual(side["final"]["released_kg"],
                                       mass-sum(p["stock"][0] for p in pipes),delta=1e-10)
                self.assertAlmostEqual(side["heat_j"],-sum(p["steel_change_j"] for p in pipes),delta=1e-6)
                self.assertEqual(side["heat_j"] > 0, bool(row["layers"]))
            self.assertAlmostEqual(*totals)
        self.assertEqual(len(self.report["convergence"]),6)

    def test_refinements(self):
        curves = self.report["convergence"]
        for pair in ((0,2),(1,3),(4,5)):
            first, second = [curves[i] for i in pair]
            self.assertEqual(first["fine"],second["coarse"])
            for side in ("left","right"):
                a,b = first[side],second[side]
                self.assertLess(b["released_kg"],a["released_kg"])
                for key in ("lip_pa","closed_pa","outlet_kg_s"):
                    self.assertLess(b[key]["mae"],a[key]["mae"])
        for short, main in zip(self.report["shortened"], self.report["cases"][1:6:2], strict=True):
            self.assertEqual(short["n"],main["n"])
            self.assertLess(short["max_relative_residual"],1e-9)
            self.assertLessEqual(short["max_cfl"],.45)
            self.assertLess(short["final"]["released_kg"], main["left"]["final"]["released_kg"])
            self.assertLess(main["left"]["final"]["released_kg"],main["right"]["final"]["released_kg"])

    def test_opposite_errors_and_bad_tee(self):
        pipes = self.report["cases"][-1]["right"]["pipes"]
        c0 = self.report["properties"]["Methane"]["sound_m_s"]
        for key, k in [("stock",0),("stock",1),("stock",2),("wall",2),("inlet",0),("lateral",1)]:
            altered = deepcopy(pipes)
            altered[1][key][k] += .01
            altered[2][key][k] -= .01
            with self.assertRaises(ValueError):
                sim.audit(altered,c0)
        altered = deepcopy(pipes)
        altered[1]["inlet"][0] += .01
        altered[1]["stock"][0] += .01
        with self.assertRaises(ValueError):
            sim.audit(altered,c0)


@unittest.skipUnless(FOLDER,"tables HEOS optionnelles")
class Integration(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.exe = cls.enterClassContext(sim.executable())
        cls.table = sim.material(cls.exe,Path(FOLDER),"Methane")

    def test_nitrogen_matches_original(self):
        blob = sim.sealed(Path(FOLDER)/"Nitrogen.bin",sim.TABLES["Nitrogen"])
        ref = json.loads((sim.HERE.parent/"tube49"/"paroi"/"resultats.json").read_bytes())
        self.assertEqual(sim.hashlib.sha256(blob[:16]+blob[40:-8192*8*8]).hexdigest(),
                         ref["tables_sha256"])

    def test_corrupted_input(self):
        prefix, tr, _ = self.table
        with self.assertRaisesRegex(ValueError,"hors table"):
            sim.call(self.exe,"check",prefix[:-16]+sim.raw(1,600000))
        with self.assertRaisesRegex(ValueError,"écart de table"):
            sim.call(self.exe,"check",prefix+tr+sim.raw(30,600000,1))
        with self.assertRaisesRegex(ValueError,"incompatible"):
            sim.simulate(self.exe,self.table,dict(CASE,gas="Nitrogen"))

    def test_independence(self):
        case = dict(CASE,cells_per_l=128,duration_s=.12)
        first = sim.simulate(self.exe,self.table,case)
        second = sim.simulate(self.exe,self.table,dict(case,left=case["right"]))
        self.assertEqual(second["left"],second["right"])
        self.assertEqual(first["right"],second["right"])
        self.assertEqual(len(first["right"]["frames"]),121)
        self.assertNotEqual(first["left"]["frames"][-1]["lip_pa"],first["right"]["frames"][-1]["lip_pa"])

    def test_twenty_off_grid_tees(self):
        branches = [{"position_m":2.2+2.9*i,"length_m":3.1} for i in range(20)]
        case = dict(CASE,cells_per_l=128,duration_s=.07,right=dict(CASE["left"],branches=branches))
        report = sim.simulate(self.exe,self.table,case)
        side = report["right"]
        self.assertEqual(len(side["pipes"]),21)
        self.assertLess(side["max_relative_residual"],1e-9)
        self.assertGreater(abs(side["pipes"][1]["inlet"][0]),1e-4)

    def test_live(self):
        case = dict(CASE,cells_per_l=128)
        saved = json.loads((sim.HERE/"resultats.json").read_bytes())["cases"][1]
        run = sim.simulate(self.exe,self.table,case)
        for s in ("left","right"):
            for k in ("lip_pa","outlet_kg_s","released_kg"):
                self.assertAlmostEqual(run[s]["frames"][-1][k]/saved[s]["final"][k],1.,places=8)
