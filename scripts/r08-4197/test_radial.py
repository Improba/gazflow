"""Rejections for command, transport, pressure and gauge counterexamples."""
import copy
import json
from pathlib import Path
import sys
import unittest

from radial import EXPECTED, REG, assess, corpus, decode, log, run, seed, selection, sector

ARCHIVE = None


class Decision(unittest.TestCase):
    def test_exact_scope(self):
        flags = dict(service=True, local=True, active=True)
        s = dict(flags,balance=True)
        all_sectors = {k:flags.copy() for k in EXPECTED}
        repair = {"sink_178", "pipe_1269"}
        self.assertTrue(assess(s,all_sectors,repair,repair,set(),False))
        for changed,new,done in ((True,set(),repair),(False,{"pipe_x"},repair),
                                  (False,set(),{"sink_178","another_pipe"})):
            self.assertFalse(assess(s,all_sectors,repair,done,new,changed))
        for flag in flags:
            wrong = copy.deepcopy(all_sectors)
            wrong["controlValve_28"][flag] = False
            self.assertFalse(assess(s,wrong,repair,repair,set(),False))
        del all_sectors[REG]
        self.assertFalse(assess(s,all_sectors,repair,repair,set(),False))


class Original(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not ARCHIVE:
            raise unittest.SkipTest("provide DAT and all archived witnesses")
        cls.source = corpus(ARCHIVE[0])
        cls.previous, cls.b, cls.end = decode(ARCHIVE[1])["B"]
        cls.groups, cls.census = selection(cls.source,cls.b)
        cls.seed = seed(cls.groups,cls.b,cls.source[1])

    def test_intersection(self):
        self.assertEqual(self.census["selected"],12)
        self.assertEqual(sum(len(s["edges"]) for s in self.groups.values()),99)
        self.assertEqual(sum(len(s["exits"]) for s in self.groups.values()),36)
        self.assertEqual(self.groups["controlValve_28"]["interval_pa"],[301325,2101325])
        self.assertEqual(self.groups["controlValve_28"]["target_pa"],1201325)
        self.assertEqual(self.groups["controlValve_64"]["target_pa"],801325)
        self.assertEqual(self.seed["seed_sha256"],
            "504198496c543462b6ff43216c417bc655272f5a11460c7ea28534ff48a22492")

    def test_seed_and_interior_violation(self):
        k = "controlValve_67"
        g = self.groups[k]
        fake = copy.deepcopy(self.b)
        for n in g["tree"]:
            fake["p"][n] = g["target_pa"]
        for pipe in g["edges"]:
            fake["internal"][pipe] = [g["target_pa"]]*len(fake["internal"][pipe])
        fake["modes"][k] = fake["modes"][REG]
        def observe():
            return sector(k,g,fake,self.source,4.1545764926743826e-10)
        before = observe()
        self.assertTrue(all(before[v] for v in ("service","active","local")))
        pipe = next(p for p in g["edges"] if fake["internal"][p])
        fake["internal"][pipe][0] = 100000000
        self.assertFalse(observe()["local"])
        self.assertIn(pipe,observe()["outside"])
        altered = copy.deepcopy(self.b)
        altered["internal"][pipe][0] += 1
        self.assertNotEqual(seed(self.groups,altered,self.source[1]), self.seed)

    def test_wrong_path_or_missing_exit(self):
        k = "controlValve_27"
        g = self.groups[k]
        for field,key in (("flow","pipe_569"),("injection","sink_174")):
            fake = copy.deepcopy(self.b)
            fake[field][key] = 0.
            self.assertFalse(sector(k,g,fake,self.source,4.1545764926743826e-10)["service"])

    def test_B_cannot_pass_as_G(self):
        targets = {k:g["target_pa"] for k,g in self.groups.items() if k != REG}
        begin = {**self.previous,**self.seed,"case":"G","added_targets_pa":targets,
                 "controls":"c"*64,"previous_controls":self.previous["controls"]}
        data = ["R08-BEGIN " + json.dumps(begin)]
        data.extend("R08-DATA " + json.dumps(dict(case="G",field=k,data=list(group.items())))
                    for k,group in self.b.items())
        data += ["R08-END " + json.dumps({**self.end,"case":"G"}),
                 "test result: ok. 1 passed; 0 failed;"]
        result = run(*ARCHIVE,"\n".join(data).encode())
        self.assertFalse(result["radial_effect"])
        self.assertEqual(len(result["missing_repairs"]),90)
        self.assertFalse(result["previous"]["E17"]["isolated_effect"])


if __name__ == "__main__":
    if len(sys.argv) == 7:
        dat, ab, c, d, e, f = map(Path,sys.argv[1:])
        ARCHIVE = dat,ab.read_bytes(),log(c,"c"),log(d,"d"),log(e,"e"),log(f,"f")
        del sys.argv[1:]
    unittest.main()
