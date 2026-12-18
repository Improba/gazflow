"""Check the exact B seed and preserve the original E120 refusal."""
import copy
import json
from pathlib import Path
import sys
import unittest

from group import ADDED, select
from read import corpus, decode
from scaled import KEY, E_COMMAND, parse, seed, study
from isolated import log, records

INPUTS = None


class Seed(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not INPUTS:
            raise unittest.SkipTest("provide DAT and archived A/B, C, D, E")
        dat, ab, _, _, e = INPUTS
        source = corpus(dat)
        cls.b, cls.data, cls.end = decode(ab)["B"]
        cls.group = select(source, cls.data)["groups"][KEY]
        cls.links = source[1]
        cls.seed = seed(cls.group, cls.data, cls.links)
        cls.header, _, cls.error = dict((k,v) for k,v,_ in records(e,cls.b))["E120"]

    def trial(self, data, end):
        start = {**self.header, **self.seed, "case":"F120"}
        rows = ["R08-BEGIN " + json.dumps(start)]
        for field,v in data.items():
            rows.append("R08-DATA " + json.dumps(dict(case="F120",field=field,data=list(v.items()))))
        rows += ["R08-END " + json.dumps({**end,"case":"F120"}),
                 "test result: ok. 1 passed; 0 failed;"]
        return "\n".join(rows).encode()

    def test_digest(self):
        self.assertEqual(self.seed["initial_pa"]["innode_3211"], ADDED[KEY])
        self.assertEqual(len(self.seed["initial_pa"]), 5)
        for field, key in (("p","sink_178"), ("flow",KEY), ("internal","pipe_3200")):
            altered = copy.deepcopy(self.data)
            if field == "internal":
                altered[field][key][0] += 1
            else:
                altered[field][key] += 1
            self.assertNotEqual(seed(self.group,altered,self.links)["seed_sha256"], self.seed["seed_sha256"])

    def test_reject_other_command_or_guess(self):
        raw = self.trial({},self.error)
        for needle in (E_COMMAND,self.seed["seed_sha256"],self.seed["warm_start_B_log_sha256"]):
            with self.assertRaises(ValueError):
                parse(raw.replace(needle.encode(), b"b"*64),self.b,self.seed)
        with self.assertRaises(ValueError):
            parse(raw.replace(b"301325.0",b"301324.0"),self.b,self.seed)

    def test_refusal_and_previous_state(self):
        kept = study(*INPUTS,self.trial({},self.error))
        self.assertEqual(kept["solution"]["refusal"], self.error["refusal"])
        self.assertFalse(kept["scaled_effect"])
        old = study(*INPUTS,self.trial(self.data,self.end))
        self.assertFalse(old["scaled_effect"])
        self.assertFalse(old["branches"][KEY]["active"])


if __name__ == "__main__":
    if len(sys.argv) == 6:
        dat, ab, c, d, e = map(Path,sys.argv[1:])
        INPUTS = dat,ab.read_bytes(),log(c,"c"),log(d,"d"),log(e,"e")
        del sys.argv[1:]
    unittest.main()
