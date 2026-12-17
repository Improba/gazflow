#!/usr/bin/env python3
"""Export the independent D02 observations as a D07 read-only bench fixture."""
from argparse import ArgumentParser
from pathlib import Path

from prepare import encoded, read, write_new


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("observations", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    archive, _ = read(args.observations)
    sensors = {
        row["id"]: row for row in archive.pop("sensors") if row["id"] != "hidden-pressure"
    }
    packets = []
    for event in archive.pop("events"):
        point = event.pop("sensor")
        if point in sensors:
            packets.append(dict(event, point=point, unit=sensors[point]["unit"]))
    args.output.mkdir()
    write_new(args.output / "historian.json", encoded(packets))
    write_new(args.output / "mapping.json", encoded({
        "schema_version": "gazflow-d07-mapping/v1",
        "archive": archive,
        "points": {
            point: {"input_unit": sensor["unit"], "max_age_ms": 60000, "sensor": sensor}
            for point, sensor in sensors.items()
        },
    }))


if __name__ == "__main__":
    main()
