use super::*;

#[test]
fn parse_windows_reads_the_busctl_envelope() {
    let payload = r#"[{"id":42,"class":"code","title":"main.rs","focus":true}]"#;
    let envelope = format!(
        r#"{{"type":"s","data":[{}]}}"#,
        serde_json::to_string(payload).unwrap()
    );
    let windows = parse_windows(&envelope);
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0].id, 42);
    assert_eq!(windows[0].class, "code");
    assert!(windows[0].focus);
}

#[test]
fn a_broken_seam_is_an_empty_list_never_a_crash() {
    for garbage in ["", "not json", r#"{"data":[]}"#, r#"{"data":["not json"]}"#] {
        assert!(parse_windows(garbage).is_empty(), "input {garbage:?}");
    }
}

#[test]
fn result_distinguishes_an_empty_desktop_from_a_broken_service() {
    assert_eq!(parse_windows_result(r#"{"data":["[]"]}"#), Ok(Vec::new()));
    for malformed in [
        "",
        r#"{"data":[]}"#,
        r#"{"data":["{}"]}"#,
        r#"{"data":["bad"]}"#,
    ] {
        assert!(parse_windows_result(malformed).is_err());
    }
}

#[test]
fn parsing_preserves_mru_order_and_skips_malformed_rows() {
    let payload = r#"[{"id":7,"class":"first"},{"id":"bad","class":"skip"},{"id":3,"class":"last","focus":true}]"#;
    let envelope = serde_json::json!({"data": [payload]}).to_string();
    let rows = parse_windows_result(&envelope).unwrap();
    assert_eq!(
        rows.iter().map(|row| row.id).collect::<Vec<_>>(),
        vec![7, 3]
    );
    assert_eq!(rows[0].title, "");
    assert!(!rows[0].focus);
    assert!(rows[1].focus);
}
