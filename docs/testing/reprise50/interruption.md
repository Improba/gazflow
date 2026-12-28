# R15 · What remains when transfer stops?

The rescue must be withheld until the end marker is present. The presence of a complete fragment in the transfer directory is insufficient.

The [test](../../../scripts/reprise50/interruption.py) starts at each scenario run of [local restart](README.md). It saves 24 actions and a pending acknowledgment, completes the 62 actions on the primary, then launches the exporter into a child process. A interruption by `os._exit(73)` prevents the normal cleanup of Python and SQLite. A breakpoint instruments the insertion iterator and three others follow real synchronizations.

| Exporter termination | Visible marker | First read without primary | Intervention to recover the 62 actions |
|---|---|---|---|
| 19 out of 38 lines inserted in the transaction | No | Rejection | Restore the primary and re-export |
| Fragment published and directory synchronized | No | Rejection | Restore the primary and re-export |
| Temporary marker synchronized before renaming | No | Rejection | Restore the primary and re-export |
| Final brand repository synchronized | Yes | Success | None |

The test makes the primary path unavailable by renaming. In the three rejections, it verifies that the missing file is indeed `fin.json` and that the target does not exist. After marking, the control compares at each primary its own header, its cycles, its acknowledgments, and the **30 received entries** in order. The engine reports 62 restored actions.

After a sudden shutdown, one or two temporary subdirectories remain in the transfer and control spaces. They are ignored during the next attempt. They may consume space and contain sensitive data. The benchmark confines them to the test's temporary directory.

## Reproduce

In the backend container, starting from `back/`, using the same example as for the [full acceptance test](README.md#repeat-the-test) and without optimized Python.

```sh
set -eu
d=$(mktemp -d)
cargo build --locked -p gazflow-server --bin gazflow-back
cargo build --locked -p gazflow-study --example surveillance42
target/debug/examples/surveillance42 backup > "$d/backup.json"
python3 -B ../scripts/reprise50/interruption.py ../scripts target/debug/gazflow-back "$d/backup.json"
```

The test covers the termination of a process, on a single filesystem, with full input available. A rename neither simulates a network partition nor an electrical outage. If the primary disappears definitively before the mark, this procedure does not restore the additional 38 actions. Multi-site persistence remains to be demonstrated.
