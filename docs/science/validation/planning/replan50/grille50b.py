"""Relever les écarts à la grille imposée et les changements de mode."""
from hashlib import sha256
import json
from pathlib import Path
import sys


EXPECTED = set(range(86550, 172801, 150))


def off_grid_windows(times):
    windows = []
    for i, t in enumerate(times):
        if t in EXPECTED or not i or times[i-1] not in EXPECTED:
            continue
        end = i+1
        while end < len(times) and times[end] not in EXPECTED:
            end += 1
        windows.append(dict(previous_s=times[i-1], first_s=t, last_s=times[end-1],
                            return_s=times[end] if end < len(times) else None, off_grid=end-i))
    return windows


def inspect(path):
    digest = sha256()
    times, changes = [], []
    previous = None
    with path.open("rb") as stream:
        header = json.loads(next(stream))
        if (header["offset_s"] != 86400
                or header["stamp"]["solver_options"]["step_control"]["max_seconds"] != 150):
            raise ValueError(f"Grille initiale inattendue dans {path}")
        for line in stream:
            row = json.loads(line)
            if row["event"] != "sample":
                end = row
                break
            digest.update(line)
            t = row["time_s"]
            times.append(t)
            mode = row["modes"]
            if previous is not None:
                for device in sorted(mode.keys() | previous.keys()):
                    if mode.get(device) != previous.get(device):
                        changes.append(dict(time_s=t, device=device, before=previous.get(device),
                                            after=mode.get(device)))
            previous = mode
        else:
            raise ValueError(f"Bilan final absent dans {path}")
        if end["event"] != "complete" or end["steps"] != len(times) or stream.read(1):
            raise ValueError(f"Journal incomplet dans {path}")
    return dict(protocol_sha256=header["protocol_sha256"], samples_sha256=digest.hexdigest(),
                complete=end, expected_steps=len(EXPECTED), off_grid_s=sorted(set(times)-EXPECTED),
                missing_s=sorted(EXPECTED-set(times)), windows=off_grid_windows(times),
                mode_changes=changes)


if __name__ == "__main__":
    folder = Path(sys.argv[1])
    results = {name: inspect(folder / (name + ".jsonl"))
               for name in ("actual_hold", "actual_quarter")}
    print(json.dumps(results, indent=2, ensure_ascii=False))
