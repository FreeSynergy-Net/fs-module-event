//! The own calendar is a FIXED choice (the oldest of the person), not the first of a list sorted by name.
//! Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given a store and a restart, when calendars are made or renamed, then the own one stays the same).
#![cfg(unix)]

mod common;

use common::{field, invoke, local, me, page_with, serve};
use fs_events::draft::{Appointments, CalendarPatch, ObjectId, Trash};
use fs_interfaces::formsource_capnp::form_source;
use fs_module_event::{Clock, LocalAppointments};
use fs_module_event_service::ensure_own_calendar;
use std::sync::Arc;
use tokio::task::LocalSet;

/// "Restart": a new provider object on the same file.
async fn reopen(path: &std::path::Path) -> LocalAppointments {
    LocalAppointments::open(path.to_str().unwrap(), me(), Clock::system())
        .await
        .unwrap()
}

#[tokio::test(flavor = "current_thread")]
async fn a_calendar_sorted_before_the_own_one_never_becomes_the_own_one_after_a_restart() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let path = dir.path().join("event.db");
    let first = reopen(&path).await;
    let (own, made) = ensure_own_calendar(&first, &me(), None, &|_| {})
        .await
        .unwrap();
    assert!(made);
    let work = first
        .create_calendar("Arbeit", None, None, None)
        .await
        .unwrap();
    let names: Vec<String> = first
        .calendars(Trash::Exclude)
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(names[0], "Arbeit", "the premise: it sorts first: {names:?}");
    drop(first);
    let second = reopen(&path).await;
    let (again, made) = ensure_own_calendar(&second, &me(), None, &|_| {})
        .await
        .unwrap();
    assert!(
        !made && again.id == own.id && again.id != work.id,
        "{again:?}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn renaming_the_own_calendar_keeps_it_the_own_one_and_the_delete_stays_forbidden() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let path = dir.path().join("event.db");
    let first = reopen(&path).await;
    let (own, _) = ensure_own_calendar(&first, &me(), None, &|_| {})
        .await
        .unwrap();
    first
        .create_calendar("Mitte", None, None, None)
        .await
        .unwrap();
    let rename = CalendarPatch {
        name: Some("Zzz".to_owned()),
        ..CalendarPatch::default()
    };
    first
        .update_calendar(own.id, own.revision, rename)
        .await
        .unwrap();
    drop(first);
    let second = reopen(&path).await;
    let (again, made) = ensure_own_calendar(&second, &me(), None, &|_| {})
        .await
        .unwrap();
    assert!(
        !made && again.id == own.id && again.name == "Zzz",
        "{again:?}"
    );
    let second = Arc::new(second);
    let id: ObjectId = again.id;
    LocalSet::new()
        .run_until(async {
            let d = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
            let (socket, _stop) = serve(d.path(), second, id).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let s = &c.client;
            let rows = page_with(s, "rows@1.0.0", "calendars", "", 100)
                .await
                .unwrap()
                .rows;
            let renamed = rows
                .iter()
                .find(|r| field(r, "name") == "Zzz")
                .unwrap()
                .0
                .clone();
            let refused = invoke(s, "calendar.delete", &renamed, &[]).await;
            assert_eq!(refused.kind, "form-source-forbidden", "{refused:?}");
        })
        .await;
}

/// `urn:uuid:<hex with dashes>` back to the id.
fn object_of(record: &str) -> ObjectId {
    let hex: String = record.trim_start_matches("urn:uuid:").replace('-', "");
    let mut b = [0u8; 16];
    for (i, x) in b.iter_mut().enumerate() {
        *x = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    ObjectId(b)
}

#[tokio::test(flavor = "current_thread")]
async fn a_new_event_without_calendar_lands_in_the_own_one_not_in_the_one_sorted_first() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let (a, own) = local().await;
            a.create_calendar("Arbeit", None, None, None).await.unwrap();
            let (found, _) = ensure_own_calendar(&*a, &me(), None, &|_| {})
                .await
                .unwrap();
            assert_eq!(found.id, own, "the start picks the own one");
            let (socket, _stop) = serve(dir.path(), a.clone(), found.id).await;
            let c = fs_rpc::connect::<form_source::Client>(&socket)
                .await
                .unwrap();
            let made = invoke(
                &c.client,
                "event.create",
                "",
                &[
                    ("title", "Meet"),
                    ("start", "2026-12-01T09:00:00"),
                    ("end", "2026-12-01T10:00:00"),
                ],
            )
            .await;
            assert!(!made.failed, "{made:?}");
            let got = a.get(object_of(&made.record)).await.unwrap().unwrap();
            assert_eq!(got.calendar, own);
        })
        .await;
}
