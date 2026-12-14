#![allow(clippy::unwrap_used)]
use super::*;
use reqwest::StatusCode;
use serde_json::json;

fn rows_of(codes: &[u64]) -> Value {
    json!({ "data": codes.iter().map(|c| json!({"statusCode": c, "outcome": "X", "data": {}})).collect::<Vec<_>>() })
}

#[test]
fn status_code_failed_is_400_and_above() {
    assert!(!status_code_failed(&json!({"statusCode": 201})));
    assert!(!status_code_failed(&json!({"statusCode": 200})));
    assert!(status_code_failed(&json!({"statusCode": 400})));
    assert!(status_code_failed(&json!({"statusCode": 409})));
    assert!(status_code_failed(&json!({"statusCode": 500})));
}

#[test]
fn a_row_without_a_status_code_counts_as_failed() {
    assert!(status_code_failed(&json!({"outcome": "EXCLUDED"})));
}

#[test]
fn check_passes_when_every_row_succeeded() {
    assert!(check(&rows_of(&[201, 201]), &STATUS_CODE, None).is_ok());
}

#[test]
fn check_fails_and_counts_failed_rows() {
    let err = check(&rows_of(&[201, 422, 409]), &STATUS_CODE, None).unwrap_err();
    assert_eq!(err.to_string(), "2 of 3 items failed");
}

#[test]
fn check_fails_on_a_non_2xx_even_with_no_failed_row() {
    let err = check(&rows_of(&[201]), &STATUS_CODE, Some(500)).unwrap_err();
    assert_eq!(err.to_string(), "HTTP 500: 0 of 1 items failed");
}

#[test]
fn a_body_without_rows_is_an_error() {
    let err = check(&json!({"id": 1}), &STATUS_CODE, None).unwrap_err();
    assert!(err.to_string().contains("expected per-item results"), "{err}");
}

#[test]
fn error_rows_are_read_from_an_api_error_body() {
    let body = rows_of(&[422]).to_string();
    let err: eyre::Report = ApiError {
        status: StatusCode::UNPROCESSABLE_ENTITY,
        formatted: "API error 422".to_string(),
        body,
    }
    .into();
    let (status, value) = rows_of_error(&err, &STATUS_CODE).expect("rows");
    assert_eq!(status, 422);
    assert_eq!(rows(&value, &STATUS_CODE).unwrap().len(), 1);
}

#[test]
fn a_plain_api_error_has_no_rows() {
    let err: eyre::Report = ApiError {
        status: StatusCode::BAD_REQUEST,
        formatted: "API error 400".to_string(),
        body: json!({"message": "codebase test"}).to_string(),
    }
    .into();
    assert!(rows_of_error(&err, &STATUS_CODE).is_none());
}

fn outcomes(values: &[&str]) -> Value {
    json!({ "results": values.iter().map(|o| json!({"targetId": "1", "outcome": o, "exclusionIds": []})).collect::<Vec<_>>() })
}

#[test]
fn outcome_failed_is_failed_prefix_only() {
    assert!(!outcome_failed(&json!({"outcome": "EXCLUDED"})));
    assert!(!outcome_failed(&json!({"outcome": "DELETED"})));
    assert!(!outcome_failed(&json!({"outcome": "SKIPPED_ALREADY_EXCLUDED"})));
    assert!(!outcome_failed(&json!({"outcome": "SKIPPED_OUT_OF_SCOPE"})));
    assert!(outcome_failed(&json!({"outcome": "FAILED_INVALID_TARGET"})));
    assert!(outcome_failed(&json!({"outcome": "FAILED_NOT_DELETED"})));
    assert!(outcome_failed(&json!({"targetId": "1"})), "no outcome counts as failed");
}

#[test]
fn outcome_rule_reads_rows_from_results_and_counts_failures() {
    assert!(check(&outcomes(&["EXCLUDED", "SKIPPED_OUT_OF_SCOPE"]), &OUTCOME, None).is_ok());
    let err = check(&outcomes(&["EXCLUDED", "FAILED_INVALID_TARGET"]), &OUTCOME, None).unwrap_err();
    assert_eq!(err.to_string(), "1 of 2 items failed");
}

#[test]
fn a_rule_reads_only_its_own_rows_key() {
    let err = check(&rows_of(&[201]), &OUTCOME, None).unwrap_err();
    assert!(err.to_string().contains("under `results`"), "{err}");
}

#[test]
fn start_status_failed_is_the_failed_status_and_a_missing_status() {
    assert!(!start_status_failed(
        &json!({"requestId": 1, "status": "STARTED", "error": null})
    ));
    assert!(!start_status_failed(
        &json!({"requestId": 1, "status": "SKIPPED", "error": null})
    ));
    assert!(start_status_failed(
        &json!({"requestId": 1, "status": "FAILED", "error": "x"})
    ));
    assert!(start_status_failed(&json!({"requestId": 1})));
}

#[test]
fn error_failed_is_a_non_null_error_and_a_missing_error() {
    assert!(!error_failed(
        &json!({"requestId": 1, "acceptedCount": 1, "error": null})
    ));
    assert!(error_failed(&json!({"requestId": 1, "error": "could not process"})));
    assert!(error_failed(&json!({"requestId": 1, "acceptedCount": 1})));
}

const TOP_LEVEL: Rule = Rule {
    rows: Rows::TopLevelArray,
    failed: status_code_failed,
};

const ARRAY_OR_SINGLE: Rule = Rule {
    rows: Rows::ArrayOrSingleObject,
    failed: status_code_failed,
};

#[test]
fn top_level_array_mode_reads_the_body_as_the_rows() {
    let body = json!([{"statusCode": 201}, {"statusCode": 400}]);
    assert_eq!(rows(&body, &TOP_LEVEL).unwrap().len(), 2);
    assert_eq!(
        check(&body, &TOP_LEVEL, None).unwrap_err().to_string(),
        "1 of 2 items failed"
    );
    assert!(check(&json!([{"statusCode": 200}]), &TOP_LEVEL, None).is_ok());
}

#[test]
fn top_level_array_mode_rejects_an_object() {
    let err = rows(&json!({"data": []}), &TOP_LEVEL).unwrap_err().to_string();
    assert!(err.contains("expected per-item results as a top-level array"), "{err}");
}

#[test]
fn array_or_single_object_mode_takes_either_shape() {
    let bulk = json!([{"statusCode": 200}, {"statusCode": 500}]);
    assert_eq!(rows(&bulk, &ARRAY_OR_SINGLE).unwrap().len(), 2);
    assert!(check(&bulk, &ARRAY_OR_SINGLE, None).is_err());

    let single = json!({"statusCode": 200, "id": 9});
    assert_eq!(rows(&single, &ARRAY_OR_SINGLE).unwrap(), vec![&single]);
    assert!(check(&single, &ARRAY_OR_SINGLE, None).is_ok());
    assert!(check(&json!({"statusCode": 422}), &ARRAY_OR_SINGLE, None).is_err());
}

#[test]
fn array_or_single_object_mode_rejects_a_scalar() {
    let err = rows(&json!("ok"), &ARRAY_OR_SINGLE).unwrap_err().to_string();
    assert!(err.contains("a top-level array or one object"), "{err}");
}

#[test]
fn error_rows_are_read_in_top_level_array_mode() {
    let err: eyre::Report = ApiError {
        status: StatusCode::MULTI_STATUS,
        formatted: "x".to_string(),
        body: json!([{"statusCode": 400}]).to_string(),
    }
    .into();
    let (status, value) = rows_of_error(&err, &TOP_LEVEL).expect("rows");
    assert_eq!(status, 207);
    assert!(value.is_array());
}

#[test]
fn item_row_of_a_success_has_a_null_error() {
    let row = item_row("policyId", &json!(9), &Ok(json!({"id": 1})));
    assert_eq!(row, json!({"policyId": 9, "result": {"id": 1}, "error": null}));
    assert!(!(EACH.failed)(&row));
}

#[test]
fn item_row_of_an_api_error_carries_the_status_and_the_message() {
    let err: eyre::Report = ApiError {
        status: StatusCode::CONFLICT,
        formatted: "API error 409 Conflict on POST /x: already accepted".to_string(),
        body: r#"{"message": "already accepted"}"#.to_string(),
    }
    .into();
    let row = item_row("policyId", &json!(9), &Err(err));
    assert_eq!(row["status"], json!(409));
    assert!(row["error"].as_str().unwrap().contains("already accepted"), "{row}");
    assert!((EACH.failed)(&row));
}

#[test]
fn item_row_of_a_transport_error_has_no_status_and_fails() {
    let row = item_row("policyId", &json!("x"), &Err(eyre::eyre!("connection reset")));
    assert_eq!(row, json!({"policyId": "x", "error": "connection reset"}));
    assert!((EACH.failed)(&row));
}

#[test]
fn each_rule_fails_the_batch_when_any_item_failed() {
    let value = json!({"data": [
        {"policyId": 9, "status": 409, "error": "conflict"},
        {"policyId": 10, "result": {}, "error": null},
    ]});
    assert_eq!(
        check(&value, &EACH, None).unwrap_err().to_string(),
        "1 of 2 items failed"
    );
}

#[test]
fn reset_rows_fail_unless_success_is_true() {
    use serde_json::json;
    assert!(!success_failed(&json!({"controlId": 1, "success": true})));
    assert!(success_failed(&json!({"controlId": 1, "success": false})));
    assert!(success_failed(&json!({"controlId": 1})));
}

#[test]
fn hris_rows_fail_unless_status_code_is_2xx() {
    assert!(!status_code_not_2xx(&json!({"statusCode": 201, "data": {}})));
    assert!(!status_code_not_2xx(&json!({"statusCode": 200, "data": null})));
    assert!(status_code_not_2xx(
        &json!({"statusCode": 400, "data": null, "error": {}})
    ));
    assert!(status_code_not_2xx(&json!({"statusCode": 302, "data": null})));
    assert!(status_code_not_2xx(&json!({"data": {}})));
}

#[test]
fn hris_rule_reads_a_top_level_array() {
    let value = json!([{"statusCode": 201, "data": {}}, {"statusCode": 400, "data": null, "error": {}}]);
    assert_eq!(
        check(&value, &HRIS, None).unwrap_err().to_string(),
        "1 of 2 items failed"
    );
    assert!(check(&json!([{"statusCode": 200, "data": null}]), &HRIS, None).is_ok());
    assert!(check(&json!({"data": []}), &HRIS, None).is_err());
}

#[test]
fn custom_data_failed_reads_status_code_error_and_id() {
    // the spec's bulk example rows
    assert!(!custom_data_failed(&json!({"id": "a", "statusCode": 200, "data": {}})));
    assert!(!custom_data_failed(&json!({"id": "a", "statusCode": 201, "data": {}})));
    assert!(custom_data_failed(
        &json!({"statusCode": 400, "data": {}, "error": {"error": {"code": 28022, "message": "bad"}}})
    ));
    // a non-2xx code alone, a set error alone
    assert!(custom_data_failed(&json!({"id": "a", "statusCode": 400})));
    assert!(custom_data_failed(&json!({"id": "a", "error": "bad"})));
    assert!(custom_data_failed(&json!({"id": "a", "statusCode": "200"})));
    // a null error is no error
    assert!(!custom_data_failed(
        &json!({"id": "a", "statusCode": 200, "error": null})
    ));
    // an id and nothing else is the saved record
    assert!(!custom_data_failed(&json!({"id": "a", "data": {}})));
}

#[test]
fn custom_data_row_with_no_id_status_code_or_error_is_unknown_and_fails() {
    assert!(custom_data_failed(&json!({"data": {"name": "x"}})));
    assert!(custom_data_failed(&json!({"id": null})));
    assert!(custom_data_failed(&json!({})));
    assert!(custom_data_failed(&json!("ok")));
}

#[test]
fn custom_data_rule_takes_a_bulk_array_or_one_object() {
    let bulk = json!([{"id": "a", "statusCode": 200}, {"statusCode": 400, "error": {"message": "bad"}}]);
    assert_eq!(
        check(&bulk, &CUSTOM_DATA, None).unwrap_err().to_string(),
        "1 of 2 items failed"
    );
    assert!(check(&json!({"id": "a", "statusCode": 201}), &CUSTOM_DATA, None).is_ok());
    assert!(check(&json!({"createdAt": "x"}), &CUSTOM_DATA, None).is_err());
    assert!(check(&Value::Null, &CUSTOM_DATA, None).is_err());
}

#[test]
fn a_single_object_error_body_is_not_read_as_rows() {
    let object: eyre::Report = ApiError {
        status: StatusCode::BAD_REQUEST,
        formatted: "x".to_string(),
        body: json!({"statusCode": 400, "message": "bad", "code": 1}).to_string(),
    }
    .into();
    assert!(rows_of_error(&object, &CUSTOM_DATA).is_none());

    let array: eyre::Report = ApiError {
        status: StatusCode::UNPROCESSABLE_ENTITY,
        formatted: "x".to_string(),
        body: json!([{"statusCode": 422, "error": {"message": "bad"}}]).to_string(),
    }
    .into();
    let (status, value) = rows_of_error(&array, &CUSTOM_DATA).expect("rows");
    assert_eq!(status, 422);
    assert!(value.is_array());
}

#[test]
fn check_accounted_fails_when_fewer_rows_come_back_than_were_sent() {
    let one = json!([{"id": "e1", "statusCode": 200}]);
    let err = check_accounted(&one, &CUSTOM_DATA, None, 3).unwrap_err();
    assert_eq!(
        err.to_string(),
        "sent 3 items, the response accounts for 1: 2 items have no outcome"
    );
    let err = check_accounted(&json!([]), &HRIS, Some(207), 2).unwrap_err();
    assert_eq!(
        err.to_string(),
        "HTTP 207: sent 2 items, the response accounts for 0: 2 items have no outcome"
    );
    assert!(check_accounted(&one, &CUSTOM_DATA, None, 1).is_ok());
    // A single-object answer is one row.
    assert!(check_accounted(&json!({"id": "e1"}), &CUSTOM_DATA, None, 1).is_ok());
    // A full count still runs the row rule.
    let failed = json!([{"statusCode": 400}]);
    assert!(check_accounted(&failed, &HRIS, None, 1).is_err());
    // Short and failed: both named.
    let err = check_accounted(&failed, &HRIS, None, 2).unwrap_err();
    assert_eq!(
        err.to_string(),
        "sent 2 items, the response accounts for 1: 1 items have no outcome; 1 of 1 items failed"
    );
}
