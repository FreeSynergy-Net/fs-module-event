//! A value or a word without a counterpart is refused or reported, never written empty or taken silently.

mod common;

use common::exchange::{JSCAL_TYPE, ex, import_text};
use common::fx;
use fs_event::jscal_out::{People, event_json};
use fs_event::words::{STATUS, word};
use fs_events::draft::{
    Appointments, Attendee, Error, Participant, ParticipationStatus, PersonArt, Roles, Status,
};
use fs_events::ids::person;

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
