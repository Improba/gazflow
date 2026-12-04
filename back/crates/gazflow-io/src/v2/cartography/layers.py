"""Read local GIS files and normalize their geometry to WGS84 for the Rust importer."""
import csv
import json
import math
import sys
from pathlib import Path

from osgeo import gdal, ogr
from pyproj import CRS, Geod, Transformer

GEOD = Geod(ellps="WGS84")


def shapefile_records(path):
    dataset = gdal.OpenEx(str(path), gdal.OF_VECTOR | gdal.OF_READONLY,
                          allowed_drivers=["ESRI Shapefile"])
    if dataset is None or dataset.GetLayerCount() != 1:
        raise ValueError(f"{path.name}: expected one shapefile layer")
    for feature in dataset.GetLayer(0):
        geom = feature.GetGeometryRef()
        yield feature.items(), json.loads(geom.ExportToJson()) if geom else None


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
                        parsed = ogr.CreateGeometryFromWkt(raw)
                        if parsed is None:
                            raise ValueError(f"invalid WKT at line {reader.line_num}")
                        geom = json.loads(parsed.ExportToJson())
                elif layout.get("x") or layout.get("y"):
                    geom = {"type": "Point", "coordinates": [row[layout["x"]], row[layout["y"]]]}
                yield row, geom
    else:
        raise ValueError(f"unknown format {fmt}")


def layer(path, cfg, fmt, layer_kind, mixed):
    declared = cfg.get("crs")
    source = CRS.from_user_input(declared) if declared else None
    if fmt == "shapefile":
        prj = path.with_suffix(".prj")
        if prj.is_file():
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
        gdal.UseExceptions()
        config = json.load(sys.stdin)
        output = {}
        mixed = config["format"] == "geojson" and Path(sys.argv[1]).samefile(sys.argv[2])
        for role, name in zip(("nodes", "edges"), sys.argv[1:]):
            output[role], output[role + "_crs"] = layer(Path(name), config[role],
                                                       config["format"], role, mixed)
        json.dump(output, sys.stdout, allow_nan=False, separators=(",", ":"))
    except Exception as exc:
        sys.exit(str(exc))
