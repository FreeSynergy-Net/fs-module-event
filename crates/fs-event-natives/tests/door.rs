//! The whole door of the module, in-process: `Guarded<Handled<EventHost>>` over the wire of `FormSource`. The words and the pages that
//! the other rows ask on the host path are asked here once through the door, so the declaration, the rights rule of the sheet
//! (`owner-only`) and the natives work together. Port of the door half of the old `rights.rs`: a bot (`AllBots`) is refused at the
//! door for every write and read, nothing is written; the owner writes and reads; the sample is read only and offers nothing.
//!
//! Pattern: Scenario test through the real wrapper (no socket: the connection is made in process, as a program that links the module).

mod common;

use common::{door, me, persons, wire_invoke, wire_page};
use fs_events::draft::{AppointmentQuery, Appointments as _};
use tokio::task::LocalSet;

const MEET: [(&str, &str); 3] = [
    ("title", "Meet"),
    ("start", "2026-12-01T09:00:00"),
    ("end", "2026-12-01T10:00:00"),
];

#[tokio::test(flavor = "current_thread")]
async fn the_owner_writes_and_reads_through_the_door() {
    LocalSet::new()
        .run_until(async {
            let (s, store, _keep) = door(false, persons, me()).await;
            let made = wire_invoke(&s, "event.create", "", &MEET).await;
            assert!(!made.failed, "{made:?}");
            assert_eq!(made.text, "event-created");
            let (rows, may) = wire_page(&s, "bars-in-time@1.1.0", "all").await.unwrap();
            assert_eq!((rows, may), (1, vec!["event.create".to_owned()]));
            let gone = wire_invoke(&s, "event.delete", &made.record, &[]).await;
            assert!(!gone.failed, "{gone:?}");
            let left = store
                .list(&AppointmentQuery::default(), None, 10)
                .await
                .unwrap();
            assert_eq!(left.items.len(), 0);
            let nope = wire_invoke(&s, "event.nope", "", &[]).await;
            assert!(
                nope.failed && nope.kind.ends_with("unknown-command"),
                "{nope:?}"
            );
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_bot_is_refused_at_the_door_and_writes_nothing() {
    LocalSet::new()
        .run_until(async {
            let (s, store, _keep) = door(false, fs_rpc::AllBots, me()).await;
            for (cmd, args) in [
                ("event.create", MEET.to_vec()),
                ("event.list", vec![]),
                ("calendar.create", vec![("title", "x")]),
            ] {
                let a = wire_invoke(&s, cmd, "", &args).await;
                assert!(a.failed && a.kind.ends_with("forbidden"), "{cmd}: {a:?}");
            }
            let left = store
                .list(&AppointmentQuery::default(), None, 10)
                .await
                .unwrap();
            assert!(left.items.is_empty(), "a bot wrote");
            let page = wire_page(&s, "bars-in-time@1.1.0", "all").await;
            assert!(
                page.is_err() || page.unwrap().0 == 0,
                "a bot read appointments"
            );
        })
        .await;
}

#[tokio::test(flavor = "current_thread")]
async fn the_sample_is_read_only_says_fake_and_offers_nothing() {
    LocalSet::new()
        .run_until(async {
            let (s, store, _keep) = door(true, persons, me()).await;
            let (rows, may) = wire_page(&s, "rows@1.0.0", "calendars").await.unwrap();
            assert_eq!(rows, 1, "the own calendar of the sample");
            assert!(may.is_empty(), "the sample offers no command");
            let a = wire_invoke(&s, "event.create", "", &MEET).await;
            assert!(a.failed && a.kind.ends_with("forbidden"), "{a:?}");
            let left = store
                .list(&AppointmentQuery::default(), None, 10)
                .await
                .unwrap();
            assert!(left.items.is_empty(), "the sample was written");
        })
        .await;
}
