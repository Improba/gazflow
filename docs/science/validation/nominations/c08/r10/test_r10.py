"""R10 analytical controls, then optional mutations of a complete local run."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

from reference import FLOORS, LAWS, MASS, OUTAGES, P0, PRESSURE, predict
from verify import audit, failed, read

FOLDER = None


class Reference(unittest.TestCase):
    def test_graph_is_not_a_witness(self):
        for law in LAWS:
            for floor in FLOORS:
                studies = [predict(law,floor,outage) for outage in OUTAGES]
                self.assertEqual([s["upper"] for s in studies],[8,5,3])
                if floor == FLOORS[0]:
                    expected = [7.8,5,3] if law == LAWS[0] else [8,5,3]
                else:
                    expected = [0.8,0.5,0.3]
                self.assertEqual([s["trials"][-1]["q"] for s in studies],expected)
                for s in studies:
                    if floor == FLOORS[1]:
                        self.assertEqual(len(s["trials"]),37)
                        self.assertTrue(all("d" in t["violations"] for t in s["trials"][:-1]))
        rough = predict(LAWS[1],FLOORS[0],None)["trials"][0]
        self.assertAlmostEqual(rough["flows"]["a"],3,delta=MASS)
        self.assertAlmostEqual(rough["flows"]["b"],5,delta=MASS)
        self.assertAlmostEqual(rough["p"],4911152.7291,delta=PRESSURE)

    def test_double_rejection_required(self):
        ref = predict(LAWS[0],FLOORS[1],None)["trials"][0]
        def edge(q,p):
            return dict(nominated_injection_kg_s=dict(min=q,max=q),pressure_anchor=q>0,
                        delivered_injection_kg_s=q,pressure_pa_abs=p)
        err = dict(diagnostics=["physical refusal"],best_phase_one=None,hydraulic_error=None,
                   boundaries=dict(s=edge(8,P0),d=edge(-8,4910941.12031)),violations=[
                       dict(object="b",quantity="edge_flow",unit="kg/s",side="max",
                            value_si=-0.001174414,tolerance_si=MASS),
                       dict(object="d",quantity="node_pressure",unit="Pa",side="min",
                            value_si=-88058.87969,tolerance_si=PRESSURE)])
        row = dict(requested_kg_s=8,failure=err)
        failed(row,ref,FLOORS[1])
        for k in (0,1):
            altered = deepcopy(row)
            del altered["failure"]["violations"][k]
            with self.assertRaises(ValueError):
                failed(altered,ref,FLOORS[1])
        err["hydraulic_error"] = {"status":"not_converged"}
        with self.assertRaises(ValueError):
            failed(row,ref,FLOORS[1])

    def test_missing_study_and_duplicates(self):
        rows = [json.dumps(dict(friction=k,floor_pa=p)) for k in LAWS for p in FLOORS]
        def log(lines):
            return ("".join("R10-DATA "+x+"\n" for x in lines)+"test result: ok. 1 passed; 0 failed;").encode()
        read(log(rows),"0")
        for altered in (rows[:-1], rows+[rows[0]], ['{"x":0,"x":1}']+rows):
            with self.assertRaises(ValueError):
                read(log(altered),"0")
        with self.assertRaises(ValueError):
            read(log(rows),"101")


class Replay(unittest.TestCase):
    def test_mutated_records(self):
        if FOLDER is None:
            self.skipTest("pass the R10 output directory for counterexamples on measured fields")
        raw = (FOLDER/"r10.log").read_bytes()
        status = (FOLDER/"r10.status").read_text()
        result = audit(raw,status)
        self.assertEqual((result["witnesses"],result["refusals"]),(12,217))
        self.assertEqual(result["compliant"],result["max_pressure_error_pa"] <= PRESSURE)
        rows = read(raw,status)
        for name,change in [
            ("hide refusal",lambda c:c[0]["failed_replays"].pop()),
            ("restore absent pipe",lambda c:c[1]["witness"]["replay"]["values"]["mass_flow_kg_s"].update(a=0)),
            ("false cut",lambda c:c[2]["graph"].update(upper_kg_s=8)),
            ("false supply",lambda c:c[0]["witness"]["boundaries"]["s"].update(delivered_injection_kg_s=8)),
            ("pressure",lambda c:c[0]["witness"]["replay"]["values"]["pressure_pa_abs"].update(d=P0)),
            ("false deficit",lambda c:c[0]["unserved"].update(maximum_kg_s=0)),
        ]:
            with self.subTest(name=name):
                altered = deepcopy(rows)
                change(altered[0]["result"]["cases"])
                payload = "".join("R10-DATA "+json.dumps(x)+"\n" for x in altered)
                with self.assertRaises(ValueError):
                    audit((payload+"test result: ok. 1 passed; 0 failed;").encode(),status)


if __name__ == "__main__":
    if len(sys.argv) == 2 and not sys.argv[1].startswith("-"):
        FOLDER = Path(sys.argv.pop())
    unittest.main()
