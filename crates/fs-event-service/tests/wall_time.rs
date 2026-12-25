//! The times of an event are wall times with a zone of their own (the kind `event`): what the calls take, what they refuse with which
//! code, and how a time of a clock change becomes an instant. Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given a service in Berlin, when a person calls, then the page and the refusal say exactly that).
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

async fn record(s: &form_source::Client, id: &str) -> Row {
    page_with(s, ONE, id, "", 10).await.unwrap().rows.remove(0)
}

fn timed<'a>(start: &'a str, end: &'a str, zone: &'a str) -> Vec<(&'a str, &'a str)> {
    let mut args = vec![("title", "T"), ("start", start), ("end", end)];
    if !zone.is_empty() {
        args.push(("zone", zone));
    }
    args
}

#[tokio::test(flavor = "current_thread")]
async fn a_zone_of_its_own_is_kept_and_the_wall_time_is_not_moved() {
    connected!(s, {
        let made = invoke(
            s,
            "event.create",
            "",
            &timed(
                "2026-12-01T09:00:00",
                "2026-12-01T10:00",
                "America/New_York",
            ),
        )
        .await;
        assert!(!made.failed, "{made:?}");
        let rec = record(s, &made.record).await;
        assert_eq!(field(&rec, "zone"), "America/New_York");
        assert_eq!(
            (field(&rec, "start"), field(&rec, "end")),
            ("2026-12-01T09:00:00", "2026-12-01T10:00:00")
        );
        // the bar is the instant of the form: New York in December is UTC-05:00
        assert_eq!(
            field(&bars(s).await[0], "start"),
            "2026-12-01T09:00:00-05:00"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn without_a_zone_the_zone_of_the_person_is_taken() {
    connected!(s, {
        let made = invoke(
            s,
            "event.create",
            "",
            &timed("2026-12-01T09:00:00", "2026-12-01T10:00:00", ""),
        )
        .await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(
            field(&record(s, &made.record).await, "zone"),
            "Europe/Berlin"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_zone_is_checked_with_its_own_codes() {
    connected!(s, {
        for (zone, kind) in [
            ("Mars/Olympus", "form-source-time-zone-unknown"),
            ("europe/berlin", "form-source-time-zone-spelling"),
            ("", "form-source-empty"),
        ] {
            let args = [
                ("title", "T"),
                ("start", "2026-12-01T09:00:00"),
                ("end", "2026-12-01T10:00:00"),
                ("zone", zone),
            ];
            let done = invoke(s, "event.create", "", &args).await;
            assert!(done.failed, "{zone:?}: {done:?}");
            assert_eq!(done.kind, kind, "{zone:?}: {done:?}");
        }
        assert!(bars(s).await.is_empty(), "a refused call wrote something");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_whole_day_is_midnight_to_midnight_without_a_zone() {
    connected!(s, {
        let day = |start, end| {
            vec![
                ("title", "Day"),
                ("all-day", "true"),
                ("start", start),
                ("end", end),
            ]
        };
        for (args, kind) in [
            (
                day("2026-12-01", "2026-12-01"),
                "form-source-time-not-midnight",
            ),
            (
                day("2026-12-01T09:00:00", "2026-12-01T00:00:00"),
                "form-source-time-not-midnight",
            ),
            (
                day("2026-12-01T00:00:00Z", "2026-12-01T00:00:00Z"),
                "form-source-time-has-offset",
            ),
        ] {
            let done = invoke(s, "event.create", "", &args).await;
            assert!(done.failed && done.kind == kind, "{args:?}: {done:?}");
        }
        let mut with_zone = day("2026-12-01T00:00:00", "2026-12-01T00:00:00");
        with_zone.push(("zone", "Europe/Berlin"));
        let done = invoke(s, "event.create", "", &with_zone).await;
        assert!(
            done.failed && done.kind == "form-source-time-zone-on-whole-day",
            "{done:?}"
        );
        assert!(bars(s).await.is_empty(), "a refused call wrote something");
        let made = invoke(
            s,
            "event.create",
            "",
            &day("2026-12-01T00:00:00", "2026-12-02T00:00:00"),
        )
        .await;
        assert!(!made.failed, "{made:?}");
        let rec = record(s, &made.record).await;
        assert_eq!(
            (
                field(&rec, "start"),
                field(&rec, "end"),
                field(&rec, "allDay")
            ),
            ("2026-12-01T00:00:00", "2026-12-02T00:00:00", "true")
        );
        assert!(
            rec.2.iter().all(|(p, _)| p != "zone"),
            "a whole day has no zone: it never shifts with one"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_time_in_the_gap_of_the_spring_change_is_kept_as_written_and_moves_forward_as_an_instant()
{
    connected!(s, {
        // Berlin skips 02:00..03:00 on 2026-03-29: 02:30 is a valid wall time (RFC 5545 3.3.5: it is read with the offset from before the gap)
        let made = invoke(
            s,
            "event.create",
            "",
            &timed("2026-03-29T02:30:00", "2026-03-29T04:30:00", ""),
        )
        .await;
        assert!(!made.failed, "{made:?}");
        let rec = record(s, &made.record).await;
        assert_eq!(
            field(&rec, "start"),
            "2026-03-29T02:30:00",
            "stored as written"
        );
        // as an instant 02:30 (+01:00) is 03:30 (+02:00): the gap length forward
        assert_eq!(
            field(&bars(s).await[0], "start"),
            "2026-03-29T03:30:00+02:00"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_time_in_the_fold_of_the_autumn_change_takes_the_earlier_offset() {
    connected!(s, {
        // Berlin has 02:00..03:00 twice on 2026-10-25: the first pass is +02:00
        let made = invoke(
            s,
            "event.create",
            "",
            &timed("2026-10-25T02:30:00", "2026-10-25T04:00:00", ""),
        )
        .await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(
            field(&bars(s).await[0], "start"),
            "2026-10-25T02:30:00+02:00"
        );
        assert_eq!(
            field(&record(s, &made.record).await, "start"),
            "2026-10-25T02:30:00"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn only_the_zone_changes_the_zone_and_keeps_the_wall_times() {
    connected!(s, {
        let made = invoke(
            s,
            "event.create",
            "",
            &timed("2026-12-01T09:00:00", "2026-12-01T10:00:00", ""),
        )
        .await;
        assert!(!made.failed, "{made:?}");
        let done = invoke(s, "event.update", &made.record, &[("zone", "Asia/Tokyo")]).await;
        assert!(!done.failed, "{done:?}");
        let rec = record(s, &made.record).await;
        assert_eq!(field(&rec, "zone"), "Asia/Tokyo");
        assert_eq!(
            (field(&rec, "start"), field(&rec, "end")),
            ("2026-12-01T09:00:00", "2026-12-01T10:00:00")
        );
        assert_eq!(
            field(&bars(s).await[0], "start"),
            "2026-12-01T09:00:00+09:00"
        );
    });
}
