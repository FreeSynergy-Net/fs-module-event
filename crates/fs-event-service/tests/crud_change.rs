//! Change and delete over the real service (a volatile store, a fixed zone), and what the service says of forms it does not draw.
//!
//! Pattern: Scenario test (given a service with one appointment, when a person changes it, then the page shows exactly that).
#![cfg(unix)]

#[macro_use]
mod common;

use common::{all, field, invoke, local, page_with, serve};
use fs_interfaces::formsource_capnp::form_source;
use tokio::task::LocalSet;

const BARS: &str = "bars-in-time@1.1.0";
const ONE: &str = "single-record@1.2.0";
const MEET: [(&str, &str); 4] = [
    ("title", "Meet"),
    ("start", "2026-12-01T09:00:00"),
    ("end", "2026-12-01T10:30:00"),
    ("location", "Café"),
];

async fn bars(s: &form_source::Client) -> Vec<common::Row> {
    page_with(s, BARS, "all", "", 100).await.unwrap().rows
}

#[tokio::test(flavor = "current_thread")]
async fn update_changes_only_what_is_given_and_keeps_the_time_otherwise() {
    connected!(s, {
        let made = invoke(s, "event.create", "", &MEET).await;
        let id = made.record.as_str();
        let moved = invoke(
            s,
            "event.update",
            id,
            &[
                ("start", "2026-12-02T09:00:00"),
                ("end", "2026-12-02T10:30:00"),
            ],
        )
        .await;
        assert!(!moved.failed, "{moved:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(
            (field(&r, "title"), field(&r, "start")),
            ("Meet", "2026-12-02T09:00:00+01:00")
        );
        let titled = invoke(s, "event.update", "", &[("id", id), ("title", "Meeting")]).await;
        assert!(!titled.failed, "{titled:?}");
        let r = bars(s).await.remove(0);
        assert_eq!(
            (field(&r, "title"), field(&r, "start"), field(&r, "end")),
            (
                "Meeting",
                "2026-12-02T09:00:00+01:00",
                "2026-12-02T10:30:00+01:00"
            )
        );
        let rec = &page_with(s, ONE, id, "", 10).await.unwrap().rows[0];
        assert_eq!(field(rec, "location"), "Café", "the place stayed");
        let cleared = invoke(s, "event.update", id, &[("location", "")]).await;
        assert!(!cleared.failed);
        let rec = &page_with(s, ONE, id, "", 10).await.unwrap().rows[0];
        assert!(all(rec, "location").is_empty(), "an empty place removes it");
        for (args, kind) in [
            (vec![], "form-source-bad-arguments"),
            (vec![("title", "")], "form-source-bad-arguments"),
            (
                vec![("end", "2026-12-02T08:00:00")],
                "form-source-bad-arguments",
            ),
        ] {
            let a = invoke(s, "event.update", id, &args).await;
            assert_eq!(a.kind, kind, "{args:?}");
        }
        let none = invoke(
            s,
            "event.update",
            "urn:uuid:00000000-0000-7000-8000-00000000abcd",
            &[("title", "x")],
        )
        .await;
        assert_eq!(none.kind, "form-source-unknown-record");
        let wrong = invoke(s, "event.update", "nonsense", &[("title", "x")]).await;
        assert_eq!(wrong.kind, "form-source-unknown-record");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn delete_removes_the_bar_and_a_second_delete_is_unknown() {
    connected!(s, {
        let made = invoke(s, "event.create", "", &MEET).await;
        let gone = invoke(s, "event.delete", &made.record, &[]).await;
        assert!(!gone.failed, "{gone:?}");
        assert_eq!(
            (gone.text.as_str(), gone.record.as_str()),
            ("event-deleted", "")
        );
        assert_eq!(bars(s).await.len(), 0);
        let again = invoke(s, "event.delete", &made.record, &[]).await;
        assert_eq!(again.kind, "form-source-unknown-record");
        let nothing = invoke(s, "event.delete", "", &[]).await;
        assert_eq!(nothing.kind, "form-source-bad-arguments");
        let other = invoke(s, "event.nope", "", &[]).await;
        assert_eq!(other.kind, "form-source-unknown-command");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn unknown_forms_and_scopes_are_told() {
    connected!(s, {
        assert!(page_with(s, "rows@1.0.0", "all", "", 10).await.is_err());
        assert!(
            page_with(s, BARS, "2026-12", "", 10).await.is_err(),
            "the only scope is `all` for now"
        );
        assert!(page_with(s, ONE, "nonsense", "", 10).await.is_err());
        assert!(
            page_with(s, BARS, "", "", 10).await.is_ok(),
            "no scope means all"
        );
    });
}
