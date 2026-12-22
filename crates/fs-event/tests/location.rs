//! The places of an appointment (step 3 of the domain, table `calendar_location`): stored, read back after the store is
//! opened anew, written to and read from JSCalendar; the details beyond the name are refused or named as lost.

#![allow(clippy::many_single_char_names, clippy::assert_is_empty)]

mod common;

use std::sync::Arc;

use common::exchange::{JSCAL_TYPE, ex, import_text, media};
use fs_events::draft::{
    AppointmentDraft, AppointmentPatch, Appointments, Error, Exchange, ExportTarget, Location,
    SeriesScope,
};
use fs_events::ids::person;
use fs_events::sample::{at, timed};
use fs_module_event::files::FileStore;
use fs_module_event::{Clock, LocalAppointments};

fn place(key: &str, name: &str) -> Location {
    Location {
        key: key.into(),
        name: name.into(),
        description: None,
        types: Vec::new(),
        coordinates: None,
        zone: None,
        relative_to: None,
        place: None,
    }
}

#[tokio::test]
async fn a_location_survives_opening_the_store_again() {
    let path = std::env::temp_dir().join(format!("fs-event-loc-{}.db", std::process::id()));
    let p = path.to_str().unwrap();
    let clock = || Clock::from_counter(Arc::new(1.into()));
    let (id, cal);
    {
        let local = LocalAppointments::open(p, person(1), clock())
            .await
            .unwrap();
        cal = local
            .create_calendar("K", None, None, None)
            .await
            .unwrap()
            .id;
        let d = AppointmentDraft {
            calendar: cal,
            uid: None,
            title: "Treffen".into(),
            when: timed(at(2026, 12, 1, 9, 0), "Europe/Berlin", 30),
            rest: AppointmentPatch {
                locations: Some(vec![place("2", "Raum 4"), place("1", "Buero")]),
                ..AppointmentPatch::default()
            },
        };
        id = local.create(d).await.unwrap().id;
    }
    let local = LocalAppointments::open(p, person(1), clock())
        .await
        .unwrap();
    let a = local.get(id).await.unwrap().unwrap();
    let got: Vec<(&str, &str)> = a
        .locations
        .iter()
        .map(|l| (l.key.as_str(), l.name.as_str()))
        .collect();
    assert_eq!(got, [("1", "Buero"), ("2", "Raum 4")], "ordered by key");
    drop(local);
    for ext in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{ext}", path.display()));
    }
}

#[tokio::test]
async fn locations_are_replaced_on_update_and_details_are_refused() {
    let f = common::fx().await;
    let a = f.make_berlin("Ort", 2, 9).await;
    let patch = AppointmentPatch {
        locations: Some(vec![place("a", "Eins")]),
        ..AppointmentPatch::default()
    };
    let a =
        f.p.update(a.id, a.revision, patch, SeriesScope::Whole)
            .await
            .unwrap();
    assert_eq!(a.locations.len(), 1);
    let gone = AppointmentPatch {
        locations: Some(Vec::new()),
        ..AppointmentPatch::default()
    };
    let a =
        f.p.update(a.id, a.revision, gone, SeriesScope::Whole)
            .await
            .unwrap();
    assert!(a.locations.is_empty());
    assert_eq!(f.count("calendar_location").await, 0);
    let mut rich = place("b", "Zwei");
    rich.description = Some("im Keller".into());
    let mut d = f.draft("X", timed(at(2026, 12, 1, 9, 0), "Europe/Berlin", 30));
    d.rest.locations = Some(vec![rich]);
    assert!(matches!(
        f.p.create(d).await,
        Err(Error::Unsupported { .. })
    ));
}

#[tokio::test]
async fn jscalendar_locations_are_read_and_written() {
    let e = ex().await;
    let ev = r#"{"@type":"Event","version":"2.0","uid":"loc-1@example.org","title":"T","start":"2026-12-01T10:00:00","timeZone":"Europe/Berlin","duration":"PT30M",
      "locations":{"1":{"@type":"Location","name":"Raum 4","coordinates":"geo:1,2"},"2":{"@type":"Location"}}}"#;
    let r = import_text(&e, ev, JSCAL_TYPE).await;
    assert_eq!((r.created.len(), r.failed.len()), (1, 0), "{r:?}");
    let fields: Vec<&str> = r.lost.iter().map(|l| l.field.as_str()).collect();
    assert!(fields.contains(&"locations/1/coordinates"), "{fields:?}");
    assert!(fields.contains(&"locations/2"), "{fields:?}");
    let a = e.local.get(r.created[0]).await.unwrap().unwrap();
    assert_eq!(a.locations.len(), 1);
    assert_eq!(a.locations[0].name, "Raum 4");
    let patch = AppointmentPatch {
        title: Some("T2".into()),
        ..AppointmentPatch::default()
    };
    let a = e
        .local
        .update(a.id, a.revision, patch, SeriesScope::Whole)
        .await
        .unwrap();
    let out =
        e.ex.export(
            &[a.id],
            &ExportTarget {
                media_type: media(JSCAL_TYPE),
                destination: None,
            },
        )
        .await
        .unwrap();
    let text = String::from_utf8(e.files.read(&out.written).await.unwrap()).unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["locations"]["1"]["name"], "Raum 4", "{text}");
    assert_eq!(v["locations"]["1"]["@type"], "Location");
}

#[tokio::test]
async fn a_location_without_a_name_is_named_as_lost_when_the_event_is_written_anew() {
    let e = ex().await;
    let ev = r#"{"@type":"Event","version":"2.0","uid":"loc-2@example.org","title":"T","start":"2026-12-01T10:00:00","timeZone":"Europe/Berlin","duration":"PT30M",
      "locations":{"1":{"@type":"Location","name":"Raum 4"},"2":{"@type":"Location"}}}"#;
    let r = import_text(&e, ev, JSCAL_TYPE).await;
    assert_eq!((r.created.len(), r.failed.len()), (1, 0), "{r:?}");
    let a = e.local.get(r.created[0]).await.unwrap().unwrap();
    let patch = AppointmentPatch {
        title: Some("T2".into()),
        ..AppointmentPatch::default()
    };
    let a = e
        .local
        .update(a.id, a.revision, patch, SeriesScope::Whole)
        .await
        .unwrap();
    let out =
        e.ex.export(
            &[a.id],
            &ExportTarget {
                media_type: media(JSCAL_TYPE),
                destination: None,
            },
        )
        .await
        .unwrap();
    let fields: Vec<&str> = out.lost.iter().map(|l| l.field.as_str()).collect();
    assert!(fields.contains(&"locations"), "{fields:?}");
}
