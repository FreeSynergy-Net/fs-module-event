//! Create, change, delete and read over the real service (a volatile store, a fixed zone). Each test names what a wrong
//! implementation would get wrong.
//!
//! Pattern: Scenario test (given a service, when a person calls, then the page shows exactly that).
#![cfg(unix)]

#[macro_use]
mod common;

use common::{Row, field, invoke, local, page_with, serve};
use fs_interfaces::formsource_capnp::form_source;
use tokio::task::LocalSet;

const BARS: &str = "bars-in-time@1.1.0";
const ONE: &str = "single-record@1.2.0";

async fn bars(s: &form_source::Client) -> Vec<Row> {
    page_with(s, BARS, "all", "", 100).await.unwrap().rows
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
        assert_eq!(field(r, "all-day"), "false");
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
                "2026-12-01T09:00:00"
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
async fn a_time_with_an_offset_is_refused_with_its_own_code_never_cut_to_wall_time() {
    connected!(s, {
        for (start, end) in [
            ("2026-12-01T08:00:00Z", "2026-12-01T09:00:00Z"),
            ("2026-12-01T09:00:00+01:00", "2026-12-01T10:00:00+01:00"),
        ] {
            let a = [("title", "Utc"), ("start", start), ("end", end)];
            let done = invoke(s, "event.create", "", &a).await;
            assert!(
                done.failed && done.kind == "form-source-time-has-offset",
                "{done:?}"
            );
        }
        assert!(bars(s).await.is_empty(), "a refused call wrote something");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn an_all_day_appointment_counts_the_last_day_and_is_never_converted() {
    connected!(s, {
        let a = [
            ("title", "Trip"),
            ("start", "2026-12-01T00:00:00"),
            ("end", "2026-12-03T00:00:00"),
            ("all-day", "true"),
        ];
        let made = invoke(s, "event.create", "", &a).await;
        assert!(!made.failed, "{made:?}");
        let r = &bars(s).await[0];
        // the bars say the LAST day (inclusive), as calendar-grid reads it: three days, not four
        assert_eq!(
            (field(r, "start"), field(r, "end"), field(r, "all-day")),
            ("2026-12-01", "2026-12-03", "true")
        );
        let rec = &page_with(s, ONE, &made.record, "", 10).await.unwrap().rows[0];
        assert_eq!(
            field(rec, "end"),
            "2026-12-03T00:00:00",
            "the dialog gets the LAST day back, at midnight, as the gesture gave it"
        );
        let same = [
            ("title", "One day"),
            ("start", "2026-12-05T00:00:00"),
            ("end", "2026-12-05T00:00:00"),
            ("all-day", "true"),
        ];
        let one = invoke(s, "event.create", "", &same).await;
        assert!(!one.failed, "end equal to start is one day");
        let rows = bars(s).await;
        let r = rows.iter().find(|r| r.0 == one.record).unwrap();
        assert_eq!(
            (field(r, "start"), field(r, "end")),
            ("2026-12-05", "2026-12-05")
        );
        let back = [
            ("title", "Back"),
            ("start", "2026-12-05T00:00:00"),
            ("end", "2026-12-04T00:00:00"),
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
        let cases: [(&str, &str, &str); 7] = [
            ("title", "", "title: must not be empty"),
            ("title", "   ", "title: must not be empty"),
            ("end", "2026-12-01T09:00:00", "end: must be after start"),
            ("end", "2026-12-01T08:00:00", "end: must be after start"),
            ("start", "tomorrow", "start: is a date-time"),
            ("end", "", "end: is missing"),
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
    use fs_interfaces::module::{Invocation, Value};
    use fs_module_event_service::EventArgs;
    let mut c = Invocation::default();
    c.args = vec![
        Value::new("title", "T"),
        Value::new("start", "2026-12-01T10:00:00"),
        Value::new("end", "2026-12-01T09:00:00"),
    ];
    let zone = fs_events::zone::iana("Europe/Berlin");
    let args = EventArgs::collect(&c, &fs_module_event_service::CREATE_ARGS).unwrap();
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
async fn a_duration_over_a_change_of_the_clock_is_exact() {
    connected!(s, {
        // spring: 2026-03-29 01:00 -> 04:00 wall time is two real hours; the end is read back as 04:00 (+02:00)
        let spring = [
            ("title", "Night"),
            ("start", "2026-03-29T01:00:00"),
            ("end", "2026-03-29T04:00:00"),
        ];
        let made = invoke(s, "event.create", "", &spring).await;
        assert!(!made.failed, "{made:?}");
        let r = &bars(s).await[0];
        assert_eq!(field(r, "start"), "2026-03-29T01:00:00+01:00");
        assert_eq!(field(r, "end"), "2026-03-29T04:00:00+02:00");
        // autumn: 2026-10-25 01:00 -> 04:00 wall time is four real hours
        let autumn = [
            ("title", "Long"),
            ("start", "2026-10-25T01:00:00"),
            ("end", "2026-10-25T04:00:00"),
        ];
        let made = invoke(s, "event.create", "", &autumn).await;
        assert!(!made.failed, "{made:?}");
        let rows = bars(s).await;
        let r = rows.iter().find(|r| field(r, "title") == "Long").unwrap();
        assert_eq!(field(r, "end"), "2026-10-25T04:00:00+01:00");
    });
}
