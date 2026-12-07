//! A dragged appointment: the catalog binds the channel `move` so that a host can send it, and the service takes what the calendar
//! grid sends (`start` and `end` as local date-times, for an all-day appointment at `00:00` and without the flag).
//!
//! Pattern: Contract test + scenario test (given an appointment, when it is dragged, then the page shows exactly the new time).
#![cfg(unix)]

#[macro_use]
mod common;

use common::{field, invoke, local, page_with, serve};
use fs_event_service::UPDATE_ARGS;
use fs_interfaces::forms::find_key;
use fs_interfaces::formsource_capnp::form_source;
use tokio::task::LocalSet;

async fn bars(s: &form_source::Client) -> Vec<common::Row> {
    page_with(s, "bars-in-time@1.1.0", "all", "", 100)
        .await
        .unwrap()
        .rows
}

/// A host sends every channel `move` writes that the module maps, under the mapped name: each of them must be a parameter of the
/// command, else the call is refused (`slot-args-not-params`). `lane` stays unmapped: moving between calendars is no command yet.
#[test]
fn move_is_bound_and_everything_it_writes_is_a_parameter() {
    let forms: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
    let map = &forms[0]["map"];
    assert_eq!(map["move"], "event.update");
    let form = find_key("bars-in-time@1.1.0").unwrap();
    let writes = form.channel("move").unwrap().writes.as_ref().unwrap();
    for w in writes {
        if let Some(name) = map[w.channel.as_str()].as_str() {
            assert!(
                UPDATE_ARGS.contains(&name),
                "`{}` is sent as `{name}`, which event.update does not take",
                w.channel
            );
        } else {
            assert!(!w.required, "`{}` must be mapped", w.channel);
        }
    }
}

const TRIP: [(&str, &str); 4] = [
    ("title", "Trip"),
    ("start", "2026-12-01"),
    ("end", "2026-12-03"),
    ("all-day", "true"),
];

async fn times(s: &form_source::Client) -> (String, String, String) {
    let r = bars(s).await.remove(0);
    let of = |f| field(&r, f).to_owned();
    (of("start"), of("end"), of("all-day"))
}

fn said(start: &str, end: &str, all_day: &str) -> (String, String, String) {
    (start.into(), end.into(), all_day.into())
}

#[tokio::test(flavor = "current_thread")]
async fn a_dragged_all_day_appointment_stays_all_day_on_the_new_days() {
    connected!(s, {
        let made = invoke(s, "event.create", "", &TRIP).await;
        let drop = [
            ("start", "2026-12-09T00:00:00"),
            ("end", "2026-12-11T00:00:00"),
        ];
        let done = invoke(s, "event.update", &made.record, &drop).await;
        assert!(!done.failed, "{done:?}");
        assert_eq!(times(s).await, said("2026-12-09", "2026-12-11", "true"));
        // dragged back (there is no revert: this is the way back)
        let back = [
            ("start", "2026-12-01T00:00:00"),
            ("end", "2026-12-03T00:00:00"),
        ];
        let done = invoke(s, "event.update", &made.record, &back).await;
        assert!(!done.failed, "{done:?}");
        assert_eq!(times(s).await, said("2026-12-01", "2026-12-03", "true"));
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_time_of_day_for_an_all_day_appointment_is_refused_not_dropped() {
    connected!(s, {
        let made = invoke(s, "event.create", "", &TRIP).await;
        for (path, text) in [
            ("start", "2026-12-02T09:00:00"),
            ("end", "2026-12-03T00:30"),
            ("end", "2026-12-03T00:00:01"),
            ("start", "2026-12-02T14:00:00+01:00"),
            ("start", "2026-12-02 and more"),
        ] {
            for flag in [None, Some(("all-day", "true"))] {
                let mut args = vec![(path, text)];
                args.extend(flag);
                let done = invoke(s, "event.update", &made.record, &args).await;
                assert!(done.failed, "{path}={text} {flag:?} was taken");
            }
        }
        assert_eq!(times(s).await, said("2026-12-01", "2026-12-03", "true"));
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_dragged_timed_appointment_takes_the_new_times() {
    connected!(s, {
        let meet = [
            ("title", "Meet"),
            ("start", "2026-12-01T09:00:00"),
            ("end", "2026-12-01T10:30:00"),
        ];
        let made = invoke(s, "event.create", "", &meet).await;
        let drop = [
            ("start", "2026-12-04T00:00:00"),
            ("end", "2026-12-04T01:30:00"),
        ];
        let done = invoke(s, "event.update", &made.record, &drop).await;
        assert!(!done.failed, "{done:?}");
        assert_eq!(
            times(s).await,
            said(
                "2026-12-04T00:00:00+01:00",
                "2026-12-04T01:30:00+01:00",
                "false"
            )
        );
    });
}
