//! Create, change, delete and read over the real service (a volatile store, a fixed zone). Each test names what a wrong
//! implementation would get wrong.
//!
//! Pattern: Scenario test (given a service, when a person calls, then the page shows exactly that).
#![cfg(unix)]

mod common;

use common::{Row, all, field, invoke, local, page_with, serve};
use fs_interfaces::formsource_capnp::form_source;
use tokio::task::LocalSet;

const BARS: &str = "bars-in-time@1.1.0";
const ONE: &str = "single-record@1.2.0";

async fn bars(s: &form_source::Client) -> Vec<Row> {
    page_with(s, BARS, "all", "", 100).await.unwrap().rows
}

macro_rules! connected {
    ($s:ident, $body:block) => {{
        let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
        LocalSet::new()
            .run_until(async {
                let (a, cal) = local().await;
                let (socket, _stop) = serve(dir.path(), a, cal).await;
                let c = fs_rpc::connect::<form_source::Client>(&socket)
                    .await
                    .unwrap();
                let $s = &c.client;
                $body
            })
            .await;
    }};
}

const MEET: [(&str, &str); 4] = [
    ("title", "Meet"),
    ("start", "2026-12-01T09:00:00"),
    ("end", "2026-12-01T10:30:00"),
    ("location", "Café"),
];

#[tokio::test(flavor = "current_thread")]
async fn a_created_appointment_is_a_bar_with_the_offset_of_its_zone_and_a_record_with_place_and_note()
 {
    connected!(s, {
        let mut args = MEET.to_vec();
        args.push(("note", "bring the plan"));
        let made = invoke(s, "event.create", "", &args).await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(made.text, "event-created");
        let rows = bars(s).await;
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!(r.0, made.record);
        assert_eq!(field(r, "title"), "Meet");
        // December: +01:00 (winter time of Berlin); the end is 90 minutes later
        assert_eq!(field(r, "start"), "2026-12-01T09:00:00+01:00");
        assert_eq!(field(r, "end"), "2026-12-01T10:30:00+01:00");
        assert_eq!(field(r, "allDay"), "false");
        assert_eq!(field(r, "calendar"), "Calendar");
        assert_eq!(r.1, ["event.update", "event.delete"]);
        let one = page_with(s, ONE, &made.record, "", 10).await.unwrap();
        assert_eq!(one.rows.len(), 1);
        let rec = &one.rows[0];
        assert_eq!(
            (
                field(rec, "location"),
                field(rec, "note"),
                field(rec, "zone"),
                field(rec, "start")
            ),
            (
                "Café",
                "bring the plan",
                "Europe/Berlin",
                "2026-12-01T09:00:00+01:00"
            )
        );
        assert!(
            one.may.is_empty(),
            "no new appointment from the page of one"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn summer_time_has_its_own_offset() {
    connected!(s, {
        let a = [
            ("title", "Summer"),
            ("start", "2026-07-01T09:00"),
            ("end", "2026-07-01T10:00"),
        ];
        assert!(!invoke(s, "event.create", "", &a).await.failed);
        assert_eq!(
            field(&bars(s).await[0], "start"),
            "2026-07-01T09:00:00+02:00"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_time_with_an_offset_is_moved_to_the_wall_time_of_the_zone() {
    connected!(s, {
        let a = [
            ("title", "Utc"),
            ("start", "2026-12-01T08:00:00Z"),
            ("end", "2026-12-01T09:00:00Z"),
        ];
        assert!(!invoke(s, "event.create", "", &a).await.failed);
        assert_eq!(
            field(&bars(s).await[0], "start"),
            "2026-12-01T09:00:00+01:00"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn an_all_day_appointment_counts_the_last_day_and_is_never_converted() {
    connected!(s, {
        let a = [
            ("title", "Trip"),
            ("start", "2026-12-01"),
            ("end", "2026-12-03"),
            ("all-day", "true"),
        ];
        let made = invoke(s, "event.create", "", &a).await;
        assert!(!made.failed, "{made:?}");
        let r = &bars(s).await[0];
        // the bars say the half-open interval [start, end): the day after the last day
        assert_eq!(
            (field(r, "start"), field(r, "end"), field(r, "allDay")),
            ("2026-12-01", "2026-12-04", "true")
        );
        let rec = &page_with(s, ONE, &made.record, "", 10).await.unwrap().rows[0];
        assert_eq!(
            field(rec, "end"),
            "2026-12-03",
            "the dialog gets the LAST day back, as the gesture gave it"
        );
        let same = [
            ("title", "One day"),
            ("start", "2026-12-05"),
            ("end", "2026-12-05"),
            ("all-day", "true"),
        ];
        assert!(
            !invoke(s, "event.create", "", &same).await.failed,
            "end equal to start is one day"
        );
        let back = [
            ("title", "Back"),
            ("start", "2026-12-05"),
            ("end", "2026-12-04"),
            ("all-day", "true"),
        ];
        assert!(invoke(s, "event.create", "", &back).await.failed);
    });
}

#[tokio::test(flavor = "current_thread")]
async fn invalid_calls_are_refused_with_field_and_reason_and_write_nothing() {
    connected!(s, {
        let base = |k: &str, v: &str| -> Vec<(String, String)> {
            let mut a: Vec<(String, String)> = vec![
                ("title".into(), "T".into()),
                ("start".into(), "2026-12-01T09:00:00".into()),
                ("end".into(), "2026-12-01T10:00:00".into()),
            ];
            a.retain(|(p, _)| p != k);
            if !v.is_empty() || k == "title" {
                a.push((k.into(), v.into()));
            }
            a
        };
        let cases: [(&str, &str, &str); 8] = [
            ("title", "", "title: must not be empty"),
            ("title", "   ", "title: must not be empty"),
            ("end", "2026-12-01T09:00:00", "end: must be after start"),
            ("end", "2026-12-01T08:00:00", "end: must be after start"),
            ("start", "tomorrow", "start: is a date-time"),
            ("end", "", "end: is missing"),
            // the clock of Berlin skips 02:00..03:00 on 2026-03-29
            (
                "start",
                "2026-03-29T02:30:00",
                "start: this time does not exist",
            ),
            ("end", "2026-12-01T10:00:30", "end: has seconds"),
        ];
        for (k, v, _why) in cases {
            let owned = base(k, v);
            let args: Vec<(&str, &str)> = owned
                .iter()
                .map(|(a, b)| (a.as_str(), b.as_str()))
                .collect();
            let a = invoke(s, "event.create", "", &args).await;
            assert!(
                a.failed && a.kind == "form-source-bad-arguments",
                "{k}={v:?}: {a:?}"
            );
            let again = invoke(s, "event.create", "", &args).await;
            assert_eq!(again.kind, a.kind);
        }
        let unknown = invoke(
            s,
            "event.create",
            "",
            &[
                ("title", "T"),
                ("start", "x"),
                ("end", "y"),
                ("color", "red"),
            ],
        )
        .await;
        assert_eq!(unknown.kind, "form-source-bad-arguments");
        let twice = invoke(s, "event.create", "", &[("title", "A"), ("title", "B")]).await;
        assert_eq!(twice.kind, "form-source-bad-arguments");
        assert!(bars(s).await.is_empty(), "a refused call wrote something");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn the_reason_names_the_field_in_the_detail() {
    // `Answer` has the kind; the detail is read through the core in `crud_core.rs`-style direct calls below
    use fs_event_service::EventArgs;
    use fs_interfaces::module::{Invocation, Value};
    let mut c = Invocation::default();
    c.args = vec![
        Value::new("title", "T"),
        Value::new("start", "2026-12-01T10:00:00"),
        Value::new("end", "2026-12-01T09:00:00"),
    ];
    let zone = fs_events::zone::iana("Europe/Berlin");
    let args = EventArgs::collect(&c, &fs_event_service::CREATE_ARGS).unwrap();
    let e = args
        .build_draft(fs_events::ids::object_id(1), Some(&zone))
        .unwrap_err();
    assert_eq!(
        (e.kind.as_str(), e.status, e.detail.as_str()),
        ("bad-arguments", 400, "end: must be after start")
    );
    let none = args
        .build_draft(fs_events::ids::object_id(1), None)
        .unwrap_err();
    assert!(none.detail.starts_with("zone:"), "{}", none.detail);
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
