//! A value or a word without a counterpart is refused or reported, never written empty or taken silently.

mod common;

use common::exchange::{ICS_TYPE, JSCAL_TYPE, ex, import_text};
use common::fx;
use fs_events::draft::{
    Appointments, Attendee, Error, Participant, ParticipationStatus, PersonArt, Roles, Status,
};
use fs_events::ids::person;
use fs_module_event::jscal_out::{People, event_json};
use fs_module_event::words::{STATUS, word};

#[test]
fn a_value_that_is_not_in_its_table_is_refused_and_not_an_empty_word() {
    let short = [(Status::Confirmed, "confirmed")];
    assert_eq!(word(&short, Status::Confirmed).unwrap(), "confirmed");
    let got = word(&short, Status::Cancelled);
    assert!(
        matches!(&got, Err(Error::Unsupported { capability, .. }) if capability == "word.Cancelled"),
        "{got:?}"
    );
    assert_eq!(word(&STATUS, Status::Cancelled).unwrap(), "cancelled");
}

/// The fifth arm (a later `PersonArt`) cannot be built here: the type is `non_exhaustive` with four variants.
#[tokio::test]
async fn each_of_the_four_kinds_of_person_is_written_with_its_own_kind() {
    let f = fx().await;
    let mut a = f.make_berlin("Treffen", 17, 9).await;
    let kinds = [
        ("p1", PersonArt::Profile, "individual"),
        ("p2", PersonArt::Person, "individual"),
        ("p3", PersonArt::Group, "group"),
        ("p4", PersonArt::Organization, "group"),
    ];
    let mut people = People::new();
    for (key, art, _) in kinds {
        let mut who = person(2);
        who.art = art;
        a.participants.push(Participant {
            key: key.into(),
            who: Attendee::Actor(who),
            roles: Roles::default(),
            status: ParticipationStatus::NeedsAction,
            expect_reply: false,
            comment: None,
            send_to: Vec::new(),
            invited_by: None,
            delegated_to: Vec::new(),
            delegated_from: Vec::new(),
            schedule_sequence: 0,
            schedule_updated: None,
        });
        people.insert(
            key.into(),
            (None, Some(format!("mailto:{key}@example.org"))),
        );
    }
    let mut losses = Vec::new();
    let v = event_json(&a, &people, None, &mut losses).unwrap();
    for (key, _, kind) in kinds {
        assert_eq!(v["participants"][key]["kind"], kind, "{key}");
    }
    assert!(losses.is_empty(), "{losses:?}");
}

#[tokio::test]
async fn a_foreign_kind_is_taken_as_a_person_and_reported_a_missing_one_is_individual() {
    let e = ex().await;
    let text = r#"{
      "@type": "Event", "version": "2.0", "uid": "kind-1@example.org", "title": "Arten",
      "start": "2026-12-01T10:00:00", "timeZone": "UTC", "duration": "PT1H",
      "participants": {
        "none": {"@type": "Participant", "email": "a@example.org"},
        "one": {"@type": "Participant", "email": "b@example.org", "kind": "individual"},
        "many": {"@type": "Participant", "email": "c@example.org", "kind": "group"},
        "odd": {"@type": "Participant", "email": "d@example.org", "kind": "robot"}
      }
    }"#;
    let r = import_text(&e, text, JSCAL_TYPE).await;
    assert_eq!((r.created.len(), r.failed.len()), (1, 0), "{r:?}");
    let a = e.local.get(r.created[0]).await.unwrap().unwrap();
    assert_eq!(a.participants.len(), 4, "{:?}", a.participants);
    assert!(
        a.participants
            .iter()
            .all(|p| matches!(p.who, Attendee::Actor(_)))
    );
    let kinds: Vec<&str> = r
        .lost
        .iter()
        .map(|l| l.field.as_str())
        .filter(|f| f.starts_with("participants/"))
        .collect();
    assert_eq!(kinds, ["participants/odd/kind"], "{:?}", r.lost);
}

/// `resource` and `location` are standard words of RFC 8984 (iCalendar: `CUTYPE=RESOURCE`/`ROOM`): they are carried as what they
/// are, with no loss. Only a word outside the standard is called unknown.
#[tokio::test]
async fn resource_and_location_are_carried_and_only_a_foreign_word_is_called_unknown() {
    let e = ex().await;
    let json = r#"{
      "@type": "Event", "version": "2.0", "uid": "kind-2@example.org", "title": "Raum",
      "start": "2026-12-01T10:00:00", "timeZone": "UTC", "duration": "PT1H",
      "participants": {
        "beamer": {"@type": "Participant", "email": "a@example.org", "kind": "resource"},
        "room": {"@type": "Participant", "email": "b@example.org", "kind": "location"},
        "odd": {"@type": "Participant", "email": "c@example.org", "kind": "robot"}
      }
    }"#;
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//self-written//kinds//EN\r\nBEGIN:VEVENT\r\nUID:kind-3@example.org\r\nDTSTAMP:20261116T080000Z\r\nDTSTART:20261201T090000Z\r\nDTEND:20261201T100000Z\r\nSUMMARY:Raum\r\nATTENDEE;CUTYPE=RESOURCE:mailto:a@example.org\r\nATTENDEE;CUTYPE=ROOM:mailto:b@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    for (text, media, odd) in [(json, JSCAL_TYPE, 1), (ics, ICS_TYPE, 0)] {
        let r = import_text(&e, text, media).await;
        assert_eq!((r.created.len(), r.failed.len()), (1, 0), "{r:?}");
        let a = e.local.get(r.created[0]).await.unwrap().unwrap();
        let count = |f: fn(&Attendee) -> bool| a.participants.iter().filter(|p| f(&p.who)).count();
        assert_eq!(count(|w| matches!(w, Attendee::Resource(_))), 1, "{media}");
        assert_eq!(count(|w| matches!(w, Attendee::Location(_))), 1, "{media}");
        let lost: Vec<(&str, &str)> = r
            .lost
            .iter()
            .filter(|l| l.field.starts_with("participants/"))
            .map(|l| (l.field.as_str(), l.reason.as_str()))
            .collect();
        let unknown = (
            "participants/odd/kind",
            "unknown kind of participant: taken as a person",
        );
        assert_eq!(lost, vec![unknown; odd], "{media}");
    }
}
