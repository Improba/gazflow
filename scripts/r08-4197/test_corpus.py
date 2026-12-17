"""A synthetic branch must not suffice for acceptance when the rest is unsupplied."""
from pathlib import Path
import math
import sys
import unittest
from read import DOWN, REG, SINK, TARGET, corpus, measure, value


DATA = Path(__file__).resolve().parents[2] / "back/dat"


class CorpusTest(unittest.TestCase):
    def test_partial_delivery(self):
        if __name__ != "__main__" and not (DATA / "GasLib-4197.net").is_file():
            self.skipTest("external GasLib-4197 corpus not installed")
        ns, es, nsq = corpus(DATA)
        internal = {k:[6e6]*(math.ceil(value(e,"length","km")/2)-1)
                    for k,e in es.items() if e.tag.endswith('}pipe')}
        p = {k:TARGET if k in DOWN else 6e6 for k in ns}
        rho = {k:.8 for k,e in ns.items() if e.tag.endswith("}sink")}
        inj = {k:0 for k in ns}
        inj[SINK] = -nsq[SINK]*.8
        flows = {k:0 for k in es}
        for k in (REG,"pipe_3201","pipe_3200"):
            flows[k] = -inj[SINK]
        data = dict(p=p,internal=internal,flow=flows,injection=inj,density=rho)
        result = dict(report=dict(relative_mass_imbalance=0,scaled_step=0,scaled_residual=0),
                      quality_iterations=3,warnings=0,
                      mode={"element":"regulator","mode":{"pressure":"regulating"}})
        def candidate():
            return measure(({"target_pa":TARGET},data,result),ns,es,nsq)[0]
        r = candidate()
        self.assertTrue(r["active"] and r["local"])
        self.assertFalse(r["service"] or r["balance"])
        internal["pipe_3200"][0] = 7000001
        self.assertFalse(candidate()["local"])
        internal["pipe_3200"].clear()
        with self.assertRaises(ValueError):
            candidate()


if __name__ == "__main__":
    DATA = Path(sys.argv.pop(1))
    unittest.main()
