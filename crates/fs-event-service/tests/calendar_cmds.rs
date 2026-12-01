//! The calendar commands over the real service: `calendar.create`, `calendar.list` and the parameter `calendar` of `event.create`.
//! Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given calendars, when a person asks, then the answer and the page agree).
#![cfg(unix)]

#[macro_use]
mod common;

use common::{field, invoke, local, page_with, serve};
use fs_interfaces::formsource_capnp::form_source;
use tokio::task::LocalSet;

const BARS: &str = "bars-in-time@1.1.0";

async fn event(s: &form_source::Client, extra: &[(&str, &str)]) -> common::Answer {
    let mut args = vec![
        ("title", "Meet"),
        ("start", "2026-12-01T09:00:00"),
        ("end", "2026-12-01T10:00:00"),
    ];
    args.extend_from_slice(extra);
    invoke(s, "event.create", "", &args).await
}

#[tokio::test(flavor = "current_thread")]
async fn create_makes_a_calendar_and_refuses_a_missing_title_or_a_bad_call() {
    connected!(s, {
        let made = invoke(
            s,
            "calendar.create",
            "",
            &[("title", "Work"), ("color", "#3366cc")],
        )
        .await;
        assert!(!made.failed, "{made:?}");
        assert!(made.record.starts_with("urn:uuid:"), "{made:?}");
        assert_eq!(made.text, "calendar-created");
        let listed = invoke(s, "calendar.list", "", &[]).await;
        assert_eq!(
            listed.text, "calendar-list:2",
            "the own one and the new one"
        );
        for (record, args) in [
            ("", vec![("color", "#fff")]),
            ("", vec![("title", "  ")]),
            ("", vec![("title", "A"), ("nope", "1")]),
            (
                "urn:uuid:00000000-0000-4000-8000-000000000000",
                vec![("title", "A")],
            ),
        ] {
            let bad = invoke(s, "calendar.create", record, &args).await;
            assert_eq!(bad.kind, "form-source-bad-arguments", "{args:?}: {bad:?}");
        }
        assert_eq!(
            invoke(s, "calendar.list", "", &[]).await.text,
            "calendar-list:2",
            "a refusal writes nothing"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn list_pages_and_filters_the_trash() {
    connected!(s, {
        for t in ["B", "C"] {
            assert!(
                !invoke(s, "calendar.create", "", &[("title", t)])
                    .await
                    .failed
            );
        }
        let first = invoke(s, "calendar.list", "", &[("limit", "2")]).await;
        assert_eq!(
            (first.text.as_str(), first.record.as_str()),
            ("calendar-list:2:more", "2")
        );
        let last = invoke(
            s,
            "calendar.list",
            "",
            &[("limit", "2"), ("cursor", &first.record)],
        )
        .await;
        assert_eq!(
            (last.text.as_str(), last.record.as_str()),
            ("calendar-list:1", "")
        );
        let only = invoke(s, "calendar.list", "", &[("trash", "only")]).await;
        assert_eq!(only.text, "calendar-list:0", "nothing in the trash");
        for (k, v) in [("trash", "all"), ("limit", "0"), ("cursor", "x")] {
            let bad = invoke(s, "calendar.list", "", &[(k, v)]).await;
            assert_eq!(bad.kind, "form-source-bad-arguments", "{k}={v}: {bad:?}");
        }
    });
}

#[tokio::test(flavor = "current_thread")]
async fn an_event_goes_to_the_named_calendar_else_to_the_own_one() {
    connected!(s, {
        let work = invoke(s, "calendar.create", "", &[("title", "Work")])
            .await
            .record;
        let named = event(s, &[("calendar", &work)]).await;
        let plain = event(s, &[]).await;
        assert!(!named.failed && !plain.failed, "{named:?} {plain:?}");
        let calendar_of = |id: &str| {
            let id = id.to_owned();
            async move {
                let rows = page_with(s, BARS, "all", "", 100).await.unwrap().rows;
                let row = rows.iter().find(|r| r.0 == id).unwrap();
                field(row, "calendar").to_owned()
            }
        };
        assert_eq!(calendar_of(&named.record).await, "Work");
        assert_eq!(
            calendar_of(&plain.record).await,
            "Calendar",
            "no parameter: the own calendar as before"
        );
        for (value, kind) in [
            (
                "urn:uuid:00000000-0000-4000-8000-000000000000",
                "form-source-unknown-record",
            ),
            ("nonsense", "form-source-bad-arguments"),
        ] {
            let bad = event(s, &[("calendar", value)]).await;
            assert_eq!(bad.kind, kind, "{value}: {bad:?}");
        }
    });
}

#[tokio::test(flavor = "current_thread")]
async fn the_calendars_are_rows_with_name_and_order_and_an_unknown_scope_is_refused() {
    connected!(s, {
        let made = invoke(s, "calendar.create", "", &[("title", "Work")]).await;
        let rows =
            |scope: &'static str| async move { page_with(s, "rows@1.0.0", scope, "", 100).await };
        let all = rows("calendars").await.unwrap().rows;
        let names: Vec<(String, String, String)> = all
            .iter()
            .map(|r| {
                (
                    r.0.clone(),
                    field(r, "name").to_owned(),
                    field(r, "order").to_owned(),
                )
            })
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert_eq!(names[1], (made.record, "Work".to_owned(), "2".to_owned()));
        assert_eq!(rows("calendars?trash=only").await.unwrap().rows.len(), 0);
        assert!(
            rows("all").await.is_err(),
            "the scope of the bars is not the scope of the rows"
        );
    });
}
