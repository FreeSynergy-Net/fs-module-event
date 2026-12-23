//! The people of a meeting: the `participants` argument of `event.create` and `event.update`, read back in the single record.
//!
//! Pattern: Scenario test (given a service, when a person names who we meet, then the record says exactly that and a bad line writes nothing).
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

async fn people(s: &form_source::Client, record: &str) -> String {
    let one = page_with(s, ONE, record, "", 10).await.unwrap();
    field(&one.rows[0], "participants").to_string()
}

async fn status_of(s: &form_source::Client, record: &str) -> String {
    let r = page_with(s, ONE, record, "", 10).await.unwrap();
    field(&r.rows[0], "status").to_string()
}

const ANNA: &str = "person:urn:uuid:00000000-0000-7000-8000-000000000001";
const BEN: &str = "person:urn:uuid:00000000-0000-7000-8000-00000000000a";

#[tokio::test(flavor = "current_thread")]
async fn the_people_of_a_meeting_are_stored_read_back_changed_and_removed() {
    connected!(s, {
        let list = format!("{ANNA} chair,attendee\n{BEN}");
        let mut args = MEET.to_vec();
        args.push(("participants", &list));
        let made = invoke(s, "event.create", "", &args).await;
        assert!(!made.failed, "{made:?}");
        // no role means attendee; the roles come back in the fixed order of the words
        assert_eq!(
            people(s, &made.record).await,
            format!("{ANNA} attendee,chair\n{BEN} attendee"),
            "who we meet is stored and read back"
        );
        // a change without the argument leaves them alone
        let kept = invoke(s, "event.update", &made.record, &[("title", "Meet again")]).await;
        assert!(!kept.failed, "{kept:?}");
        assert!(
            people(s, &made.record).await.contains(BEN),
            "an update that names no people keeps them"
        );
        // the list replaces, an empty text removes
        let only = invoke(s, "event.update", &made.record, &[("participants", ANNA)]).await;
        assert!(!only.failed, "{only:?}");
        assert_eq!(people(s, &made.record).await, format!("{ANNA} attendee"));
        let none = invoke(s, "event.update", &made.record, &[("participants", "")]).await;
        assert!(!none.failed, "{none:?}");
        assert_eq!(
            people(s, &made.record).await,
            "",
            "an empty text removes them all"
        );
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_bad_people_line_is_refused_with_its_line_and_nothing_is_written() {
    connected!(s, {
        for (list, why) in [
            ("Anna", "expected <kind>:<id>"),
            (
                "robot:urn:uuid:00000000-0000-7000-8000-000000000001",
                "unknown kind",
            ),
            (
                "person:urn:uuid:00000000-0000-7000-8000-000000000001 boss",
                "unknown role",
            ),
            ("person:not-a-reference", "is no reference"),
        ] {
            let mut args = MEET.to_vec();
            args.push(("participants", list));
            let made = invoke(s, "event.create", "", &args).await;
            assert!(made.failed, "{list:?} must be refused");
            assert!(
                made.text.contains(why) || format!("{made:?}").contains(why),
                "{list:?}: {made:?}"
            );
        }
        let twice = format!("{ANNA}\n{ANNA} chair");
        let mut args = MEET.to_vec();
        args.push(("participants", &twice));
        assert!(
            invoke(s, "event.create", "", &args).await.failed,
            "the same person twice"
        );
        assert!(bars(s).await.is_empty(), "a refusal writes nothing");
    });
}

#[tokio::test(flavor = "current_thread")]
async fn sending_the_list_again_keeps_the_answers_and_two_references_with_one_tail_are_two_people()
{
    connected!(s, {
        // the same list twice: nothing is reset (the module has no answer yet, so the visible proof is that the line stays the same)
        let list = format!("{ANNA} chair\n{BEN}");
        let mut args = MEET.to_vec();
        args.push(("participants", &list));
        let made = invoke(s, "event.create", "", &args).await;
        assert!(!made.failed, "{made:?}");
        let again = invoke(s, "event.update", &made.record, &[("participants", &list)]).await;
        assert!(!again.failed, "{again:?}");
        assert_eq!(
            people(s, &made.record).await,
            format!("{ANNA} chair\n{BEN} attendee")
        );
        // two different references that end in the same text are two people, not "the same person twice"
        let a = "person:urn:uuid:00000000-0000-7000-8000-000000000001";
        let b = "person:https://example.org/people/urn:uuid:00000000-0000-7000-8000-000000000001";
        let two = format!("{a}\n{b}");
        let r = invoke(s, "event.update", &made.record, &[("participants", &two)]).await;
        assert!(!r.failed, "{r:?}");
        assert_eq!(people(s, &made.record).await.lines().count(), 2);
    });
}

#[tokio::test(flavor = "current_thread")]
async fn a_meeting_can_be_cancelled_by_its_status_and_a_bad_status_is_refused() {
    connected!(s, {
        let mut args = MEET.to_vec();
        args.push(("participants", ANNA));
        let made = invoke(s, "event.create", "", &args).await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(
            status_of(s, &made.record).await,
            "confirmed",
            "a new meeting is confirmed"
        );
        let bad = invoke(s, "event.update", &made.record, &[("status", "maybe")]).await;
        assert!(bad.failed, "an unknown status is refused");
        let cancelled = invoke(s, "event.update", &made.record, &[("status", "cancelled")]).await;
        assert!(!cancelled.failed, "{cancelled:?}");
        assert_eq!(status_of(s, &made.record).await, "cancelled");
        assert!(
            people(s, &made.record).await.contains(ANNA),
            "the people stay on a cancelled meeting"
        );
    });
}
