"""Read local GIS files and normalize their geometry to WGS84 for the Rust importer."""
import codecs
import csv
import json
import math
import re
import struct
import sys
from pathlib import Path

from pyproj import CRS, Geod, Transformer

GEOD = Geod(ellps="WGS84")
NUMBER = r"[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?"
POINT = rf"{NUMBER}(?:\s+{NUMBER}){{1,3}}"
LINE = rf"\(\s*{POINT}(?:\s*,\s*{POINT})*\s*\)"
WKT = {
    "Point": re.compile(rf"POINT\s*(?:Z|M|ZM)?\s*\(\s*{POINT}\s*\)", re.I),
    "LineString": re.compile(rf"LINESTRING\s*(?:Z|M|ZM)?\s*{LINE}", re.I),
    "MultiLineString": re.compile(rf"MULTILINESTRING\s*(?:Z|M|ZM)?\s*\(\s*{LINE}(?:\s*,\s*{LINE})*\s*\)", re.I),
}
# DBF language byte, used only without a .cpg file.
CODE_PAGES = {0x00: "latin-1", 0x01: "cp437", 0x02: "cp850", 0x03: "cp1252", 0x57: "cp1252"}


def wkt_geometry(text, line):
    kind = next((kind for kind, form in WKT.items() if form.fullmatch(text.strip())), None)
    if kind is None:
        raise ValueError(f"invalid WKT at line {line}, expected POINT, LINESTRING or MULTILINESTRING")
    lines = [[[float(value) for value in point.split()] for point in line.split(",")]
             for line in re.findall(r"\(([^()]*)\)", text)]
    coordinates = {"Point": lines[0][0], "LineString": lines[0], "MultiLineString": lines}[kind]
    return {"type": kind, "coordinates": coordinates}


def sibling(path, suffix):
    """Companion of a shapefile, whatever the case of its extension."""
    return next((file for file in sorted(path.parent.iterdir())
                 if file.stem == path.stem and file.suffix.lower() == suffix), None)


def shapes(path):
    """Points and polylines of a .shp file, Z and M variants included (ESRI specification, 1998)."""
    data = path.read_bytes()
    if len(data) < 100 or struct.unpack(">i", data[:4])[0] != 9994:
        raise ValueError(f"{path.name}: not a shapefile")
    offset = 100
    while offset < len(data):
        _, words = struct.unpack_from(">2i", data, offset)
        body = data[offset + 8:offset + 8 + 2 * words]
        if words < 2 or len(body) != 2 * words:
            raise ValueError(f"{path.name}: truncated file")
        offset += 8 + 2 * words
        kind = struct.unpack_from("<i", body)[0]
        if kind == 0:
            yield None
        elif kind in (1, 11, 21):
            yield {"type": "Point", "coordinates": struct.unpack_from("<2d", body, 4)}
        elif kind in (3, 13, 23):
            parts, count = struct.unpack_from("<2i", body, 36)
            starts = [*struct.unpack_from(f"<{parts}i", body, 44), count]
            flat = struct.unpack_from(f"<{2 * count}d", body, 44 + 4 * parts)
            points = list(zip(flat[::2], flat[1::2]))
            lines = [points[a:b] for a, b in zip(starts, starts[1:])]
            yield ({"type": "LineString", "coordinates": lines[0]} if parts == 1
                   else {"type": "MultiLineString", "coordinates": lines})
        else:
            raise ValueError(f"{path.name}: unexpected shape type {kind}, expected points or polylines")


def encoding(path, language):
    declared = sibling(path, ".cpg")
    if declared:
        name = re.sub(r"^(ANSI|OEM)\s*", "", declared.read_text("ascii", errors="replace").strip(), flags=re.I)
        name = {"65001": "utf-8", "88591": "latin-1"}.get(name, name)
        name = "cp" + name if name.isdigit() else name
    else:
        name = CODE_PAGES.get(language)
    try:
        return codecs.lookup(name or "").name
    except LookupError:
        raise ValueError(f"{path.name}: unknown text encoding, add a .cpg file such as UTF-8") from None


def attributes(path):
    """Rows of the .dbf table, None for a deleted row."""
    table = sibling(path, ".dbf")
    if table is None:
        raise ValueError(f"{path.name}: missing .dbf file")
    data = table.read_bytes()
    count, header, width = struct.unpack_from("<I2H", data, 4)
    text = encoding(path, data[29])
    columns, start, offset = [], 1, 32
    while offset + 32 <= header and data[offset] != 0x0D:
        name = data[offset:offset + 11].split(b"\0")[0].decode(text).strip()
        kind, length, decimals = chr(data[offset + 11]), data[offset + 16], data[offset + 17]
        if kind == "C":
            length += decimals << 8
        columns.append((name, kind, decimals, start, start + length))
        start += length
        offset += 32
    if len({column[0] for column in columns}) != len(columns):
        raise ValueError(f"{table.name}: duplicate column names")
    if len(data) < header + count * width or start > width:
        raise ValueError(f"{table.name}: truncated file")
    for number in range(count):
        row = data[header + number * width:header + (number + 1) * width]
        yield None if row[:1] == b"*" else {
            name: cell(row[a:b], kind, decimals, text) for name, kind, decimals, a, b in columns}


def cell(raw, kind, decimals, text):
    value = raw.decode(text).split("\0")[0].strip(" ")
    if kind in "NF":
        if not value or value.startswith("*"):
            return None
        return int(value) if decimals == 0 and re.fullmatch(r"[-+]?\d+", value) else float(value)
    return value or None


def shapefile_records(path):
    for geometry, row in zip(shapes(path), attributes(path), strict=True):
        if row is not None:
            yield row, geometry


def records(path, layout, fmt):
    if not path.is_file():
        raise ValueError(f"missing local file {path}")
    if fmt == "shapefile":
        yield from shapefile_records(path)
    elif fmt == "geojson":
        with path.open(encoding="utf-8-sig") as src:
            doc = json.load(src)
        if doc.get("type") != "FeatureCollection":
            raise ValueError("expected GeoJSON FeatureCollection")
        for feature in doc["features"]:
            if feature.get("type") != "Feature" or not isinstance(feature.get("properties"), dict):
                raise ValueError("invalid GeoJSON Feature or properties")
            yield feature["properties"], feature.get("geometry")
    elif fmt == "csv":
        with path.open(encoding="utf-8-sig", newline="") as src:
            reader = csv.DictReader(src, strict=True)
            if not reader.fieldnames or len(set(reader.fieldnames)) != len(reader.fieldnames):
                raise ValueError("missing or duplicate CSV headers")
            for row in reader:
                if None in row or None in row.values():
                    raise ValueError(f"malformed CSV record at line {reader.line_num}")
                geom = None
                if layout.get("wkt"):
                    raw = row[layout["wkt"]]
                    if raw:
                        geom = wkt_geometry(raw, reader.line_num)
                elif layout.get("x") or layout.get("y"):
                    geom = {"type": "Point", "coordinates": [row[layout["x"]], row[layout["y"]]]}
                yield row, geom
    else:
        raise ValueError(f"unknown format {fmt}")


def layer(path, cfg, fmt, layer_kind, mixed):
    declared = cfg.get("crs")
    source = CRS.from_user_input(declared) if declared else None
    if fmt == "shapefile":
        prj = sibling(path, ".prj")
        if prj:
            sidecar = CRS.from_wkt(prj.read_text(encoding="utf-8-sig"))
            if source and not source.equals(sidecar, ignore_axis_order=True):
                raise ValueError(f"{path.name}: declared CRS conflicts with {prj.name}")
            source = sidecar
    transformer = Transformer.from_crs(source, "OGC:CRS84", always_xy=True) if source else None

    def position(pair):
        if not transformer:
            raise ValueError("geometry needs a declared CRS or .prj file")
        x, y = transformer.transform(float(pair[0]), float(pair[1]), errcheck=True)
        if not (-180 <= x <= 180 and -90 <= y <= 90):
            raise ValueError(f"position outside WGS84 bounds: {x}, {y}")
        return [x, y]

    rows = []
    for idx, (props, geom) in enumerate(records(path, cfg, fmt), 1):
        try:
            row = {"properties": props}
            if geom is not None:
                typ, coords = geom["type"], geom["coordinates"]
                if mixed and ((layer_kind == "nodes" and typ in ("LineString", "MultiLineString"))
                              or (layer_kind == "edges" and typ == "Point")):
                    continue
                if layer_kind == "nodes" and typ == "Point":
                    row["position"] = position(coords)
                elif layer_kind == "edges" and typ in ("LineString", "MultiLineString"):
                    segments = [coords] if typ == "LineString" else coords
                    if not segments or any(len(segment) < 2 for segment in segments):
                        raise ValueError("empty or incomplete polyline")
                    lines = [[position(p) for p in segment] for segment in segments]
                    if any(a[-1] != b[0] for a, b in zip(lines, lines[1:])):
                        raise ValueError("multipart line has disconnected or unordered parts")
                    row["geodesic_m"] = math.fsum(GEOD.line_length(*zip(*line)) for line in lines)
                else:
                    raise ValueError(f"unexpected geometry {typ} in {layer_kind}")
            rows.append(row)
        except (ValueError, KeyError, TypeError, IndexError, RuntimeError) as err:
            raise ValueError(f"{path.name}, record {idx}: {err}") from err
    return rows, source.to_string() if source else None


if __name__ == "__main__":
    try:
        config = json.load(sys.stdin)
        output = {}
        mixed = config["format"] == "geojson" and Path(sys.argv[1]).samefile(sys.argv[2])
        for role, name in zip(("nodes", "edges"), sys.argv[1:]):
            output[role], output[role + "_crs"] = layer(Path(name), config[role],
                                                       config["format"], role, mixed)
        json.dump(output, sys.stdout, allow_nan=False, separators=(",", ":"))
    except Exception as exc:
        sys.exit(str(exc))
