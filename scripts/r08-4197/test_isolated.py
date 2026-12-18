"""Small counterexamples. A refused solve and a relabelled B must remain negative."""
import copy
import json
from pathlib import Path
import sys
import unittest

from isolated import CASES, ADDED, LINK, REG, TARGETS, decision, diagnose, inspect, log, records
from read import decode
from group import decode_c

INPUTS = None


def fake(previous, data, end):
    rows = []
    for case, k in CASES.items():
        controls = case[1:].rjust(64,"0")
        begin = {**previous,"case":case,"previous_controls":previous["controls"],
                 "added_targets_pa":{k:ADDED[k]},"controls":controls}
        rows.append("R08-BEGIN " + json.dumps(begin))
        for field,v in data.items():
            rows.append("R08-DATA " + json.dumps(dict(case=case,field=field,data=list(v.items()))))
        result = copy.deepcopy(end)
        if "refusal" in result:
            result["refusal"]["model_stamp"]["boundaries_sha256"] = controls
        rows.append("R08-END " + json.dumps({**result,"case":case}))
    rows.append("test result: ok. 1 passed; 0 failed;")
    return "\n".join(rows).encode()


class Negative(unittest.TestCase):
    def test_bad_trace(self):
        seed = dict(stage="seed",device=LINK,pressure_ref_pa=10101325,flow_ref_kg_s=100,
                    injection_kg_s=-.2,flow_kg_s=.2,upstream_pa=9e6,downstream_pa=9e6,
                    passing=False,anchor_up=False,anchor_down=False,iteration=0,warm=False,reason=None)
        stage = {**seed,"stage":"first_stage","iteration":1,"downstream_pa":8850000,"passing":True}
        self.assertEqual(len(diagnose([seed,stage],None,True)),2)
        for bad in ([], [seed], [seed,stage,stage], [seed,{**stage,"passing":False}]):
            with self.assertRaises(ValueError):
                diagnose(bad,None,True)

    def test_bad_command(self):
        b = dict(case="B",controls="b"*64,baseline="a"*64)
        raw = fake(b, {}, {})
        self.assertEqual(len(list(records(raw,b))),3)
        for bad in (raw+raw, raw.replace(b"476325",b"476326"), raw.replace(b"E17",b"E62"),
                    raw.replace(b'00000017"',b'00000062"'),raw[:-30]):
            with self.assertRaises(ValueError):
                list(records(bad,b))

    def test_missing_service(self):
        summary = dict(balance=True, service=True, tolerance_kg_s=1e-10)
        k = CASES["E17"]
        watch = dict(direct_open=True,delivered=True,continuity_kg_s=0,
                     valve_flow_margin_normal_m3_h=1,exit_flow_margin_normal_m3_h=1)
        branches = {key:dict(delivered=True,active=key in (REG,k),local=True,
                             direct_open=key not in (REG,k),flow_margins_thousand_normal_m3_h={key:1})
                    for key in TARGETS}
        self.assertTrue(decision(summary,branches,k,watch,[],False))
        for extra in (dict(delivered=False),dict(direct_open=False),dict(continuity_kg_s=2e-10)):
            self.assertFalse(decision(summary,branches,k,{**watch,**extra},[],False))
        self.assertFalse(decision(summary,branches,k,watch,["pipe_x"],False))
        for key in branches:
            bad = copy.deepcopy(branches)
            bad[key]["delivered"] = False
            self.assertFalse(decision(summary,bad,k,watch,[],False))


class Original(unittest.TestCase):
    def test_failures(self):
        if not INPUTS:
            self.skipTest("provide DAT and archived logs")
        _, ab, c, _ = INPUTS
        b, data, end = decode(ab)["B"]
        _, _, failure = decode_c(c,b)
        refused = inspect(*INPUTS,fake(b,{},failure),False)
        self.assertFalse(refused["supported"])
        self.assertTrue(all(v["same_blocker"] for v in refused["cases"].values()))
        relabel = inspect(*INPUTS,fake(b,data,end),False)
        self.assertFalse(relabel["supported"])
        self.assertTrue(all(not v["changed_modes"] for v in relabel["cases"].values()))


if __name__ == "__main__":
    if len(sys.argv) == 5:
        dat, ab, c, d = map(Path,sys.argv[1:])
        INPUTS = dat, ab.read_bytes(), log(c,"c"), log(d,"d")
        del sys.argv[1:]
    unittest.main()
