//! The own calendar is a FIXED choice (the oldest of the person), not the first of a list sorted by name.
//! Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given a store and a restart, when calendars are made or renamed, then the own one stays the same).

mod common;

use common::{field, invoke, me, page_with, world, world_over};
use fs_events::draft::{Appointments, CalendarPatch, ObjectId, Trash};
use fs_module_event::LocalAppointments;
use fs_module_event_natives::ensure_own_calendar;
use std::sync::Arc;

/// "Restart": a new provider object on the same file.
async fn reopen(path: &std::path::Path) -> LocalAppointments {
    LocalAppointments::open(
        path.to_str().unwrap(),
        me(),
        Arc::new(fs_types::SystemClock),
    )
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
    let _: ObjectId = again.id;
    let s = &world_over(second).await;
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
    let w = world().await;
    let (a, own) = (Arc::clone(w.store()), w.calendar());
    a.create_calendar("Arbeit", None, None, None).await.unwrap();
    let (found, _) = ensure_own_calendar(&*a, &me(), None, &|_| {})
        .await
        .unwrap();
    assert_eq!(found.id, own, "the start picks the own one");
    let s = &world_over(Arc::clone(&a)).await;
    let made = invoke(
        s,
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
}

/// Port of `rights.rs::the_own_calendar_is_made_once_and_found_after`: a second start writes nothing and says so.
#[tokio::test(flavor = "current_thread")]
async fn the_own_calendar_is_made_once_and_found_after() {
    let w = world().await;
    let (a, first) = (Arc::clone(w.store()), w.calendar());
    let zone = fs_events::zone::iana("Europe/Berlin");
    let lines = std::cell::RefCell::new(Vec::new());
    let (again, made) = ensure_own_calendar(&*a, &me(), Some(&zone), &|m| {
        lines.borrow_mut().push(m.to_owned());
    })
    .await
    .unwrap();
    assert!(!made && again.id == first, "a second start writes nothing");
    assert!(lines.borrow()[0].contains("found"), "{:?}", lines.borrow());
    assert_eq!(a.calendars(Trash::Exclude).await.unwrap().len(), 1);
}
