"""Check every tracked backend blob in the temporary unmodified source snapshot."""
from hashlib import sha1
import json
import os
from pathlib import Path
import subprocess
import sys

from campagne import PLAN, require


def git(*args):
    return subprocess.check_output(["git", *args])


def verify(source):
    tree = git("rev-parse", PLAN["revision"] + ":back").decode().strip()
    require(tree == PLAN["back_tree"], "Unexpected backend tree")
    entries = git("ls-tree", "-r", "-z", tree).split(b"\x00")
    checked = 0
    for entry in filter(None, entries):
        metadata, name = entry.split(b"\t", 1)
        mode, kind, expected = metadata.decode().split()
        path = source / "back" / os.fsdecode(name)
        require(kind == "blob" and mode in ("100644", "100755") and path.is_file()
                and not path.is_symlink() and bool(path.stat().st_mode & 0o111) == (mode == "100755"),
                f"Unexpected tracked file {path}")
        content = path.read_bytes()
        header = f"blob {len(content)}\x00".encode()
        require(sha1(header + content).hexdigest() == expected, f"Source differs from Git: {path}")
        checked += 1
    print(json.dumps(dict(revision=PLAN["revision"], back_tree=tree, tracked_backend_files=checked), indent=2))


if __name__ == "__main__":
    verify(Path(sys.argv[1]))
