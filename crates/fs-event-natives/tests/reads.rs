//! The read commands over the real service: `event.get`, `event.list`, `event.search`. Each test names what a wrong implementation
//! would get wrong. The answer of a read is the scope to open and the count of the first page; the records come from `page`.
//!
//! Pattern: Scenario test (given appointments, when a person asks, then the answer and the page agree).

#[macro_use]
mod common;

use common::{Row, field, invoke, page_with};

const BARS: &str = "bars-in-time@1.1.0";

async fn make(s: &common::World, title: &str, day: &str) -> String {
    let start = format!("{day}T09:00:00");
    let end = format!("{day}T10:00:00");
    let made = invoke(
        s,
        "event.create",
        "",
        &[("title", title), ("start", &start), ("end", &end)],
    )
    .await;
    assert!(!made.failed, "{made:?}");
    made.record
}

async fn titles(s: &common::World, scope: &str) -> Vec<String> {
    let rows: Vec<Row> = page_with(s, BARS, scope, "", 100).await.unwrap().rows;
    let mut t: Vec<String> = rows.iter().map(|r| field(r, "title").to_owned()).collect();
    t.sort();
    t
}

#[tokio::test(flavor = "current_thread")]
async fn get_answers_the_record_and_refuses_an_unknown_or_deleted_one() {
    connected!(s, {
        let id = make(s, "Meet", "2026-12-01").await;
        for call in [[("id", id.as_str())].as_slice(), [].as_slice()] {
            let record = if call.is_empty() { id.as_str() } else { "" };
            let got = invoke(s, "event.get", record, call).await;
            assert!(!got.failed, "{got:?}");
            assert_eq!(
                (got.record.as_str(), got.text.as_str()),
                (id.as_str(), "event-found")
            );
        }
        let none = invoke(s, "event.get", "", &[]).await;
        assert_eq!(
            none.kind, "form-source-bad-arguments",
            "no id at all: {none:?}"
        );
        let unknown = invoke(
            s,
            "event.get",
            "",
            &[("id", "urn:uuid:00000000-0000-4000-8000-000000000000")],
        )
        .await;
        assert_eq!(unknown.kind, "form-source-unknown-record");
        let gone = invoke(s, "event.delete", &id, &[]).await;
        assert!(!gone.failed, "{gone:?}");
        let after = invoke(s, "event.get", "", &[("id", id.as_str())]).await;
        assert_eq!(
            after.kind, "form-source-unknown-record",
            "a deleted one is in the trash, not found"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn list_filters_by_time_span_and_trash_and_pages() {
    connected!(s, {
        let (a, b, c) = (
            make(s, "Early", "2026-12-01").await,
            make(s, "Middle", "2026-12-10").await,
            make(s, "Late", "2026-12-20").await,
        );
        let all = invoke(s, "event.list", "", &[]).await;
        assert_eq!(
            (all.record.as_str(), all.text.as_str()),
            ("all", "event-list:3")
        );
        // from inclusive, to exclusive, the day is its midnight in the zone of the owner (Berlin)
        let span = invoke(
            s,
            "event.list",
            "",
            &[("from", "2026-12-05"), ("to", "2026-12-15")],
        )
        .await;
        assert!(!span.failed, "{span:?}");
        assert_eq!(span.text, "event-list:1");
        assert_eq!(
            titles(s, &span.record).await,
            ["Middle"],
            "the scope of the answer shows the same set"
        );
        let upto = invoke(s, "event.list", "", &[("to", "2026-12-10T09:00")]).await;
        assert_eq!(
            titles(s, &upto.record).await,
            ["Early"],
            "`to` is exclusive: an appointment starting at `to` is not in"
        );
        // paging: one per page, the answer says there is more
        let one = invoke(s, "event.list", "", &[("limit", "1")]).await;
        assert_eq!(one.text, "event-list:1:more");
        // trash
        assert!(!invoke(s, "event.delete", &b, &[]).await.failed);
        assert_eq!(invoke(s, "event.list", "", &[]).await.text, "event-list:2");
        let only = invoke(s, "event.list", "", &[("trash", "only")]).await;
        assert_eq!(titles(s, &only.record).await, ["Middle"]);
        let inc = invoke(s, "event.list", "", &[("trash", "include")]).await;
        assert_eq!(inc.text, "event-list:3");
        assert_eq!(titles(s, &inc.record).await, ["Early", "Late", "Middle"]);
        let _ = (a, c);
        // bad values are refused with the field, nothing is guessed
        for bad in [
            [("trash", "all")].as_slice(),
            [("limit", "0")].as_slice(),
            [("limit", "501")].as_slice(),
            [("from", "tomorrow")].as_slice(),
            [("from", "2026-12-10"), ("to", "2026-12-10")].as_slice(),
            [("color", "red")].as_slice(),
        ] {
            let r = invoke(s, "event.list", "", bad).await;
            assert_eq!(r.kind, "form-source-bad-arguments", "{bad:?}: {r:?}");
        }
    });
}

#[tokio::test(flavor = "current_thread")]
async fn search_finds_text_without_regard_to_case_and_combines_with_the_span() {
    connected!(s, {
        make(s, "Dentist Müller", "2026-12-01").await;
        make(s, "Team lunch", "2026-12-02").await;
        let id = make(s, "Dentist again", "2026-12-20").await;
        let found = invoke(s, "event.search", "", &[("text", "DENTIST")]).await;
        assert!(!found.failed, "{found:?}");
        assert_eq!(found.text, "event-search:2");
        assert_eq!(
            titles(s, &found.record).await,
            ["Dentist Müller", "Dentist again"]
        );
        let umlaut = invoke(s, "event.search", "", &[("text", "müller")]).await;
        assert_eq!(
            umlaut.text, "event-search:1",
            "Unicode lower-casing, not ASCII only"
        );
        let span = invoke(
            s,
            "event.search",
            "",
            &[("text", "dentist"), ("from", "2026-12-10")],
        )
        .await;
        assert_eq!(titles(s, &span.record).await, ["Dentist again"]);
        assert_eq!(
            invoke(s, "event.search", "", &[("text", "nothing like it")])
                .await
                .text,
            "event-search:0"
        );
        // a search does not find what is in the trash, unless asked
        assert!(!invoke(s, "event.delete", &id, &[]).await.failed);
        assert_eq!(
            invoke(s, "event.search", "", &[("text", "again")])
                .await
                .text,
            "event-search:0"
        );
        let trashed = invoke(
            s,
            "event.search",
            "",
            &[("text", "again"), ("trash", "only")],
        )
        .await;
        assert_eq!(trashed.text, "event-search:1");
        for bad in [[].as_slice(), [("text", "  ")].as_slice()] {
            let r = invoke(s, "event.search", "", bad).await;
            assert_eq!(r.kind, "form-source-bad-arguments", "{bad:?}: {r:?}");
        }
    });
}

#[tokio::test(flavor = "current_thread")]
async fn an_unknown_scope_of_the_bars_is_an_empty_page() {
    // Changed (behaviour): an unknown scope is an EMPTY page in person (the old core refused it `unknown-scope` 404).
    connected!(s, {
        invoke(
            s,
            "event.create",
            "",
            &[
                ("title", "A"),
                ("start", "2026-12-01T09:00"),
                ("end", "2026-12-01T10:00"),
            ],
        )
        .await;
        for scope in ["nope", "all?color=red"] {
            assert!(
                page_with(s, BARS, scope, "", 10)
                    .await
                    .unwrap()
                    .rows
                    .is_empty(),
                "scope {scope:?}"
            );
        }
    });
}

#[test]
fn the_read_argument_lists_are_the_parameters_of_the_file() {
    use fs_module_event_natives::{GET_ARGS, LIST_ARGS, SEARCH_ARGS};
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/commands.json")).unwrap();
    let names = |k: &str| -> Vec<String> {
        let c = file["commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["capability"] == k);
        c.unwrap()["params"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["path"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names("event.get"), GET_ARGS);
    assert_eq!(names("event.list"), LIST_ARGS);
    assert_eq!(names("event.search"), SEARCH_ARGS);
}
