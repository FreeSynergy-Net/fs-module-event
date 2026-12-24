//! The calendar commands over the real service: `calendar.create`, `calendar.list` and the parameter `calendar` of `event.create`.
//! Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given calendars, when a person asks, then the answer and the page agree).

#[macro_use]
mod common;

use common::{field, invoke, page_with};

const BARS: &str = "bars-in-time@1.1.0";

async fn event(s: &common::World, extra: &[(&str, &str)]) -> common::Answer {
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
        // An unknown scope word of the rows is refused (`unknown-scope`, rule 6 of the contract), as before the conversion.
        assert!(
            rows("all").await.is_err(),
            "the scope of the bars is not the scope of the rows"
        );
    });
}

async fn calendar_names(s: &common::World, scope: &'static str) -> Vec<String> {
    let rows = page_with(s, "rows@1.0.0", scope, "", 100)
        .await
        .unwrap()
        .rows;
    rows.iter().map(|r| field(r, "name").to_owned()).collect()
}

#[tokio::test(flavor = "current_thread")]
async fn rename_sets_the_given_fields_only_and_refuses_empty_or_unknown() {
    connected!(s, {
        let work = invoke(
            s,
            "calendar.create",
            "",
            &[("title", "Work"), ("color", "#3366cc")],
        )
        .await
        .record;
        let done = invoke(s, "calendar.rename", &work, &[("title", " Job ")]).await;
        assert!(!done.failed, "{done:?}");
        assert_eq!(
            (done.record.as_str(), done.text.as_str()),
            (work.as_str(), "calendar-renamed")
        );
        assert_eq!(calendar_names(s, "calendars").await, ["Calendar", "Job"]);
        let by_id = invoke(s, "calendar.rename", "", &[("id", &work), ("color", "")]).await;
        assert!(
            !by_id.failed,
            "id works as the record, an empty colour is allowed: {by_id:?}"
        );
        for (record, args, kind) in [
            (work.as_str(), vec![], "form-source-bad-arguments"),
            (
                work.as_str(),
                vec![("title", "  ")],
                "form-source-bad-arguments",
            ),
            (
                work.as_str(),
                vec![("nope", "1")],
                "form-source-bad-arguments",
            ),
            ("", vec![("title", "A")], "form-source-bad-arguments"),
            (
                "urn:uuid:00000000-0000-4000-8000-000000000000",
                vec![("title", "A")],
                "form-source-unknown-record",
            ),
        ] {
            let bad = invoke(s, "calendar.rename", record, &args).await;
            assert_eq!(bad.kind, kind, "{record} {args:?}: {bad:?}");
        }
        assert_eq!(
            calendar_names(s, "calendars").await,
            ["Calendar", "Job"],
            "a refusal writes nothing"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn delete_trashes_the_calendar_and_its_events_but_never_the_own_calendar() {
    connected!(s, {
        let own = page_with(s, "rows@1.0.0", "calendars", "", 100)
            .await
            .unwrap()
            .rows[0]
            .0
            .clone();
        let work = invoke(s, "calendar.create", "", &[("title", "Work")])
            .await
            .record;
        let meet = event(s, &[("calendar", &work)]).await.record;
        let kept = event(s, &[]).await.record;
        let refused = invoke(s, "calendar.delete", &own, &[]).await;
        assert_eq!(
            refused.kind, "form-source-forbidden",
            "the own calendar stays: {refused:?}"
        );
        assert_eq!(calendar_names(s, "calendars").await.len(), 2);
        let gone = invoke(s, "calendar.delete", &work, &[]).await;
        assert!(!gone.failed && gone.text == "calendar-deleted", "{gone:?}");
        assert_eq!(calendar_names(s, "calendars").await, ["Calendar"]);
        assert_eq!(calendar_names(s, "calendars?trash=only").await, ["Work"]);
        let ids: Vec<String> = page_with(s, BARS, "all", "", 100)
            .await
            .unwrap()
            .rows
            .iter()
            .map(|r| r.0.clone())
            .collect();
        assert!(
            ids.contains(&kept) && !ids.contains(&meet),
            "its event went with it: {ids:?}"
        );
        for again in [&work, "urn:uuid:00000000-0000-4000-8000-000000000000"] {
            let bad = invoke(s, "calendar.delete", again, &[]).await;
            assert_eq!(bad.kind, "form-source-unknown-record", "{again}: {bad:?}");
        }
        let into_it = event(s, &[("calendar", &work)]).await;
        assert!(
            into_it.failed,
            "no new appointment into a trashed calendar: {into_it:?}"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn the_rows_offer_rename_everywhere_and_delete_except_for_the_own_calendar() {
    connected!(s, {
        invoke(s, "calendar.create", "", &[("title", "Work")]).await;
        let shown = page_with(s, "rows@1.0.0", "calendars", "", 100)
            .await
            .unwrap();
        let offers: Vec<&Vec<String>> = shown.rows.iter().map(|r| &r.1).collect();
        assert_eq!(offers[0], &["calendar.rename".to_owned()], "own: no delete");
        assert_eq!(
            offers[1],
            &["calendar.rename".to_owned(), "calendar.delete".to_owned()]
        );
    });
}
