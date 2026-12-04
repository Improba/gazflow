use gazflow_io::import::mapping::resolve_string;
use serde_json::json;

#[test]
fn integer_numeric_identifiers_match_dbf_and_csv_without_altering_text_ids() {
    assert_eq!(
        resolve_string(&json!({"id":12.0}), "id").as_deref(),
        Some("12")
    );
    assert_eq!(
        resolve_string(&json!({"id":"0012"}), "id").as_deref(),
        Some("0012")
    );
}
