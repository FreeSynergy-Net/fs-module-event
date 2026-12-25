//! A dragged appointment: the catalog binds the channel `move` so that a host can send it, and the service takes what the calendar
//! grid sends (`start` and `end` as local date-times, for an all-day appointment at `00:00` and without the flag).
//!
//! Pattern: Contract test + scenario test (given an appointment, when it is dragged, then the page shows exactly the new time).
#![cfg(unix)]

#[macro_use]
mod common;

use common::{field, invoke, local, page_with, serve};
use fs_interfaces::forms::find_key;
use fs_interfaces::formsource_capnp::form_source;
use fs_module_event_service::UPDATE_ARGS;
use tokio::task::LocalSet;

async fn bars(s: &form_source::Client) -> Vec<common::Row> {
    page_with(s, "bars-in-time@1.1.0", "all", "", 100)
        .await
        .unwrap()
        .rows
}

/// A host sends for a gesture only the values the command declares. So a binding that only displays (`lane` = `calendar`, colour and
/// grouping) is fine, but a gesture whose command declares NONE of the values it changes is an error, and so is a required value
/// the command does not take. The host rule is true from fs-kernel-forms commit 166fb11f (no forms tag carries it yet).
#[test]
fn move_is_bound_and_the_command_takes_what_it_must_change() {
    let forms: serde_json::Value =
        serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
    let map = &forms[0]["map"];
    assert_eq!(map["move"], "event.update");
    assert_eq!(map["lane"], "calendar");
    let form = find_key("bars-in-time@1.1.0").unwrap();
    let writes = form.channel("move").unwrap().writes.as_ref().unwrap();
    let declared = |channel: &str| {
        map[channel]
            .as_str()
            .is_some_and(|name| UPDATE_ARGS.contains(&name))
    };
    assert!(
        writes.iter().any(|w| declared(&w.channel)),
        "event.update takes none of the values `move` changes"
    );
    for w in writes.iter().filter(|w| w.required) {
        assert!(declared(&w.channel), "`{}` must be a parameter", w.channel);
    }
}

const TRIP: [(&str, &str); 4] = [
    ("title", "Trip"),
    ("start", "2026-12-01T00:00:00"),
    ("end", "2026-12-03T00:00:00"),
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
