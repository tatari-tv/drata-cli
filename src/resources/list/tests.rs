#![allow(clippy::unwrap_used)]
use super::*;
use crate::cli::{CreatedAtSort, SortDirection, SortTypeLimited};
use serde_json::json;

fn order<S: ValueEnum + Clone + Send + Sync + 'static>(sort: Option<S>, dir: Option<SortDirection>) -> SortArgs<S> {
    SortArgs { sort, sort_dir: dir }
}

#[test]
fn ordered_appends_sort_and_direction() {
    let got = ordered(
        "/groups?q=a",
        &order(Some(SortTypeLimited::UpdatedAt), Some(SortDirection::Desc)),
    );
    assert_eq!(got, "/groups?q=a&sort=updatedAt&sortDir=DESC");
}

#[test]
fn ordered_leaves_the_path_alone_without_flags() {
    assert_eq!(ordered("/groups", &order::<CreatedAtSort>(None, None)), "/groups");
}

#[test]
fn listed_ignores_count() {
    let list = ListArgs {
        order: order(Some(SortTypeLimited::CreatedAt), None),
        all: false,
        count: true,
    };
    assert_eq!(listed("/workspaces", &list), "/workspaces?sort=createdAt");
}

#[test]
fn count_path_asks_for_one_item_and_the_total() {
    assert_eq!(count_path("/groups"), "/groups?size=1&includeTotalCount=true");
    assert_eq!(
        count_path("/groups?sort=createdAt"),
        "/groups?sort=createdAt&size=1&includeTotalCount=true"
    );
}

#[test]
fn total_of_reads_pagination_total_count() {
    let page = json!({"data": [{"id": 1}], "pagination": {"cursor": "c", "totalCount": 42}});
    assert_eq!(total_of("/groups", &page).unwrap(), json!({"totalCount": 42}));
}

#[test]
fn total_of_refuses_a_missing_or_null_total() {
    for page in [
        json!({"data": [], "pagination": {"cursor": null}}),
        json!({"data": [], "pagination": {"cursor": null, "totalCount": null}}),
        json!({}),
    ] {
        let err = total_of("/groups", &page).unwrap_err().to_string();
        assert!(err.contains("/groups") && err.contains("totalCount"), "{err}");
    }
}
