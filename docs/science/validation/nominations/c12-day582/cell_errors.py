"""Diagnostic of absolute cell residuals for journals already audited by audit_day.py."""
import argparse
from hashlib import sha256
import json
from math import fsum
from pathlib import Path
import runpy
from types import SimpleNamespace


def residual(before, after, volume, dt):
    a, b = after
    start, end = before
    d1 = a["density_kg_m3"] - start["density_kg_m3"]
    d2 = b["density_kg_m3"] - end["density_kg_m3"]
    return (0.5 * volume * (d1+d2)
            - dt * (a["mass_flow_kg_s"] - b["mass_flow_kg_s"]))


def report(path, audit_path, reader, xml, source):
    audit = json.loads(audit_path.read_bytes())
    digest = sha256()
    with path.open('rb') as stream:
        first = stream.readline()
        digest.update(first)
        header = json.loads(first)
        reader.require(audit['trial'] == header['trial'] and
                       audit['protocol_sha256'] == header['protocol_sha256'] == reader.SHA and
                       audit['source_sha256'] == header['steady_transcript_sha256'] == sha256(source).hexdigest(),
                       "different trial, protocol or source")
        day = reader.Day(header, json.loads(source.splitlines()[1]), xml)
        data = {k: [] for k in day.volumes}
        previous = header['pipes']
        cumulative = 0.
        for i in range(1, reader.SPEC['steps'] + 1):
            line = stream.readline()
            digest.update(line)
            sample = json.loads(line)
            current = sample['pipes']
            cumulative += sample['step_error_kg']
            reader.require(sample['time_s'] == i * reader.DT and sample['event'] == "sample"
                           and sample['cumulative_error_kg'] == cumulative
                           and previous.keys() == current.keys() == data.keys(), 'coverage')
            for k, v in day.volumes.items():
                data[k].append(residual(previous[k], current[k], v, reader.DT))
            previous = current
        digest.update(stream.read())
    reader.require(audit['journal_sha256'] == digest.hexdigest()
                   and audit['solver_balance_kg'] == cumulative, 'audit mismatch')
    values = [v for series in data.values() for v in series]
    totals = {k: fsum(series) for k, series in data.items()}
    return dict(trial=audit['trial'], journal_sha256=digest.hexdigest(),
                solver_balance_kg=cumulative, count=len(values),
                signed_cells_kg=fsum(values), absolute_cells_kg=fsum(map(abs, values)),
                max_abs_cell_kg=max(map(abs, values)), largest_signed_pipe_kg=sorted(
                    totals.items(), key=lambda item: -abs(item[1]))[:3])


if __name__ == '__main__':
    args = argparse.ArgumentParser(description=__doc__)
    for key in ('repository', 'data', 'source', 'journal', 'audit'):
        args.add_argument(key, type=Path)
    opt = args.parse_args()
    file = opt.repository / 'docs/science/validation/nominations/c12-day582/audit_day.py'
    reader = SimpleNamespace(**runpy.run_path(str(file)))
    result = report(opt.journal, opt.audit, reader, reader.base.read_xml(opt.data), opt.source.read_bytes())
    print(json.dumps(result, indent=2, allow_nan=False))
