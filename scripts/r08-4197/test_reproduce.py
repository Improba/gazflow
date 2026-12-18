"""Fresh and archived evidence must not be interchangeable."""
import json
from pathlib import Path
import sys
import unittest

from group import ADDED, decode_trial
from isolated import log
from reproduce import CONTROLS, reproduce, uninstrumented

INPUTS = None


class Evidence(unittest.TestCase):
    def test_trace_or_failed_binary(self):
        footer = b"test result: ok. 1 passed; 0 failed;"
        uninstrumented(footer,1)
        for forgery in (b"R08-TRACE {}\n"+footer,footer+b"\n"+footer,footer.replace(b"ok.",b"FAILED.")):
            with self.assertRaises(ValueError):
                uninstrumented(forgery,1)

    def test_new_digest_and_mode_are_both_required(self):
        b = dict(case="B", baseline="a"*64, controls="b"*64)
        fresh = dict(fresh_ab=True, warm_start_B_log_sha256="d"*64)
        d = {**b,**fresh,"case":"D","added_targets_pa":ADDED,
             "previous_controls":b["controls"],"controls":CONTROLS["D"]}
        rows = ["R08-BEGIN "+json.dumps(d),'R08-END {"case":"D"}',
                "test result: ok. 1 passed; 0 failed;"]
        raw = "\n".join(rows).encode()
        decode_trial(raw,{**b,**fresh},"D",ADDED)
        for forged in (raw.replace(b"true",b"false"),raw.replace(b"d"*64,b"e"*64)):
            with self.assertRaises(ValueError):
                decode_trial(forged,{**b,**fresh},"D",ADDED)
        with self.assertRaises(ValueError):
            decode_trial(raw,b,"D",ADDED,CONTROLS["D"])


class Run(unittest.TestCase):
    def test_reject_modified_B_and_missing_interior(self):
        if not INPUTS:
            self.skipTest("provide DAT and fresh OUT")
        dat,folder = INPUTS
        files = {k:log(folder,k) for k in ("r08","c","d","e","f","g")}
        with self.assertRaises(ValueError):
            reproduce(dat,{**files, "r08":files["r08"]+b"\n"})
        lines = files["g"].splitlines()
        i = next(i for i,s in enumerate(lines) if s.startswith(b"R08-DATA ") and b'"internal"' in s)
        with self.assertRaises(ValueError):
            reproduce(dat,{**files, "g":b"\n".join(lines[:i]+lines[i+1:])})


if __name__ == "__main__":
    if len(sys.argv) == 3:
        INPUTS = tuple(map(Path,sys.argv[1:]))
        del sys.argv[1:]
    unittest.main()
