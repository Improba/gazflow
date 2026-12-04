use gazflow_core::network::Element;
use gazflow_io::v2::cartography::{Mapping, import};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

struct Files(PathBuf);
impl Files {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "gazflow-gis-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn put(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }
}
impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn mapping(format: &str) -> Value {
    json!({"format":format,"atmosphere_pa_abs":98000.0,
      "nodes":{"crs":"EPSG:4326","fields":{"id":{"field":"id"},"kind":{"default":"interior"},"elevation":{"default":10.0,"unit":"m"}}},
      "edges":{"crs":"EPSG:4326","fields":{"id":{"field":"id"},"kind":{"default":"pipe"},"from":{"field":"from"},"to":{"field":"to"},
      "diameter":{"field":"diam","unit":"mm"},"roughness":{"default":0.1,"unit":"mm"},"max_pressure":{"field":"p","unit":"bar_g"}}}})
}
fn parse(v: &Value) -> Mapping {
    serde_json::from_value(v.clone()).unwrap()
}
#[test]
fn csv_preserves_id_and_reports_geometry_and_defaults() {
    let dir = Files::new();
    let nodes = dir.put("n.csv", "id,x,y,boundary\n0012,0,0,50\n12,1,1,\n");
    let edges = dir.put(
        "e.csv",
        "id,from,to,diam,p,geom\ne,0012,12,500,40,\"LINESTRING(0 0,1 0,1 1)\"\n",
    );
    let mut m = mapping("csv");
    m["nodes"]["x"] = json!("x");
    m["nodes"]["y"] = json!("y");
    m["edges"]["wkt"] = json!("geom");
    m["nodes"]["fields"]["pressure"] = json!({"field":"boundary","unit":"bar_abs","optional":true});
    let out = import(&nodes, &edges, &parse(&m)).unwrap();
    assert_eq!(out.conditions.pressure_pa_abs.len(), 1);
    assert_eq!(
        out.conditions.pressure_pa_abs["0012"].pascals(),
        5_000_000.0
    );
    let Element::Pipe {
        link,
        length_m,
        diameter_m,
        pressure_max_pa_abs,
        ..
    } = &out.network.elements[0]
    else {
        panic!("expected pipe")
    };
    assert_eq!((&link.from, &link.to), (&"0012".into(), &"12".into()));
    // Independent WGS84 reference: 1 degree on the equator plus the meridian arc 0..1 deg.
    assert!((length_m.metres() - 221893.87935107236).abs() < 1e-5);
    assert_eq!(diameter_m.metres(), 0.5);
    assert_eq!(pressure_max_pa_abs.unwrap().pascals(), 4098000.0);
    assert!(
        out.applied
            .iter()
            .any(|e| e.object == "e" && e.field == "length" && e.source == "geodesic_wgs84")
    );
    assert!(
        out.applied
            .iter()
            .any(|e| e.object == "e" && e.field == "roughness" && e.source == "mapping_default")
    );
    m["edges"]["fields"]["diameter"]
        .as_object_mut()
        .unwrap()
        .remove("unit");
    let e = import(&nodes, &edges, &parse(&m)).unwrap_err();
    assert_eq!(
        (e.object.as_str(), e.field.as_str()),
        ("mapping", "diameter")
    );
    m["edges"]["fields"]["diameter"]["unit"] = json!("mm");
    m.as_object_mut().unwrap().remove("atmosphere_pa_abs");
    assert_eq!(
        import(&nodes, &edges, &parse(&m)).unwrap_err().field,
        "max_pressure"
    );
}

fn geojson_files(dir: &Files) -> (PathBuf, PathBuf) {
    let nodes = json!({"type":"FeatureCollection","features":[
        {"type":"Feature","properties":{"id":12.0},"geometry":{"type":"Point","coordinates":[0,0]}},
        {"type":"Feature","properties":{"id":"002"},"geometry":{"type":"Point","coordinates":[1,0]}}]});
    let edges = json!({"type":"FeatureCollection","features":[{"type":"Feature","properties":{"id":"P","from":12,"to":"002","diam":200,"p":1},
        "geometry":{"type":"LineString","coordinates":[[0,0],[1,0]]}}]});
    (
        dir.put("nodes.geojson", &nodes.to_string()),
        dir.put("edges.geojson", &edges.to_string()),
    )
}
#[test]
fn geojson_preserves_text_and_normalizes_integral_numeric_ids() {
    let dir = Files::new();
    let (n, e) = geojson_files(&dir);
    let result = import(&n, &e, &parse(&mapping("geojson"))).unwrap();
    assert_eq!(result.network.nodes[0].id, "12");
    assert_eq!(result.network.elements[0].link().to, "002");
    let mut m = mapping("geojson");
    m["edges"].as_object_mut().unwrap().remove("crs");
    assert!(
        import(&n, &e, &parse(&m))
            .unwrap_err()
            .message
            .contains("CRS")
    );
}
#[test]
fn projected_shapefile_uses_prj_and_rejects_conflict() {
    let dir = Files::new();
    let (n, e) = geojson_files(&dir);
    // DBF has one type per column. Use lexical IDs for this two-layer reprojection test.
    let mut node_layer: Value = serde_json::from_slice(&fs::read(&n).unwrap()).unwrap();
    node_layer["features"][0]["properties"]["id"] = json!("12");
    fs::write(&n, node_layer.to_string()).unwrap();
    for (input, output) in [(&n, "n.shp"), (&e, "e.shp")] {
        assert!(
            Command::new("/usr/bin/python3")
                .args([
                    "-I",
                    "-c",
                    r#"
from osgeo import gdal
import sys
ds=gdal.VectorTranslate(sys.argv[2],sys.argv[1],format='ESRI Shapefile',dstSRS='EPSG:3857')
assert ds is not None
"#
                ])
                .arg(input)
                .arg(dir.0.join(output))
                .status()
                .unwrap()
                .success()
        );
    }
    let mut m = mapping("shapefile");
    m["nodes"].as_object_mut().unwrap().remove("crs");
    m["edges"].as_object_mut().unwrap().remove("crs");
    let n = dir.0.join("n.shp");
    let e = dir.0.join("e.shp");
    let out = import(&n, &e, &parse(&m)).unwrap();
    let Element::Pipe { length_m, .. } = &out.network.elements[0] else {
        panic!("expected pipe")
    };
    assert!((length_m.metres() - 111319.49079327357).abs() < 1e-5);
    m["nodes"]["crs"] = json!("EPSG:4326");
    assert!(
        import(&n, &e, &parse(&m))
            .unwrap_err()
            .message
            .contains("conflicts")
    );
}

#[test]
fn named_diagnostics_for_mixed_geojson_topology_corpus() {
    let dir = gazflow_io::workspace::docs_dir().join("testing/corpus/synthetic/topo-errors");
    let config = parse(&json!({"format":"geojson",
        "nodes":{"crs":"EPSG:4326","fields":{
            "id":{"field":"ID_NOEUD"},"kind":{"field":"TYPE","values":{"ALIM":"entry","LIVR":"exit","JONC":"interior"}},
            "elevation":{"field":"ALTITUDE_M","unit":"m"},"pressure":{"field":"P_CONSIGNE_BAR","unit":"bar_abs","optional":true}}},
        "edges":{"crs":"EPSG:4326","fields":{"id":{"field":"ID_CANA"},"kind":{"default":"pipe"},
            "from":{"field":"NOEUD_AMONT"},"to":{"field":"NOEUD_AVAL"},"length":{"field":"LONGUEUR_M","unit":"m"},
            "roughness":{"field":"RUGOSITE_MM","unit":"mm"},"diameter":{"field":"DIAMETRE_MM","unit":"mm"}}}}));
    for (name, expected) in [("orphan-node", "ORPHAN"), ("disconnected", "S2")] {
        let path = dir.join(format!("{name}.geojson"));
        let error = import(&path, &path, &config).unwrap_err();
        assert_eq!(
            (error.object.as_str(), error.field.as_str()),
            (expected, "connectivity")
        );
    }
    let path = dir.join("no-slack.geojson");
    let out = import(&path, &path, &config).unwrap();
    let error = out
        .network
        .validate_simulation(&out.conditions)
        .unwrap_err();
    assert_eq!(error.object, "A");
    assert!(error.message.contains("explicit fixed pressure"));
}
