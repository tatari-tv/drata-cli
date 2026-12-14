#![allow(clippy::unwrap_used)]
use super::review_deadline;

#[test]
fn a_bare_date_expands_to_midnight_utc() {
    assert_eq!(review_deadline("2026-12-31").unwrap(), "2026-12-31T00:00:00.000Z");
    assert_eq!(review_deadline("2028-02-29").unwrap(), "2028-02-29T00:00:00.000Z");
}

#[test]
fn an_rfc3339_date_time_passes_through() {
    for ok in [
        "2026-12-31T00:00:00.000Z",
        "2026-12-31T23:59:59Z",
        "2026-12-31t08:30:00z",
        "2026-12-31T08:30:00.5+05:30",
        "2026-12-31T08:30:00-08:00",
    ] {
        assert_eq!(review_deadline(ok).unwrap(), ok, "{ok}");
    }
}

#[test]
fn anything_else_is_refused() {
    for bad in [
        "",
        "2026-12",
        "2026-13-01",
        "2026-02-30",
        "2027-02-29",
        "12/31/2026",
        "2026-12-31T00:00:00",
        "2026-12-31T24:00:00Z",
        "2026-12-31T00:00:00.Z",
        "2026-12-31T00:00:00+0800",
        "2026-12-31 00:00:00Z",
        "tomorrow",
        "2026-12-31Té0:00:00Z",
    ] {
        let err = review_deadline(bad).expect_err(bad);
        assert!(err.contains("YYYY-MM-DD"), "{bad}: {err}");
    }
}
