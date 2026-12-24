//! The `participants` argument of `event.create` and `event.update`: who we meet.
//!
//! Pattern: Builder (one text argument becomes the typed participants of the port; nothing else is taken, a bad line is a refusal with its
//! line number and its reason, and nothing is written). One participant per line: `<kind>:<id>` and, after a space, the roles
//! separated by commas. The kind is a word of `PERSON_ART_WORDS` (`person`, `profile`, `group`, `organization`); the id is the
//! reference of the person in the person directory (`urn:uuid:...`), never a name or a typed mail address. The roles are
//! `owner`, `attendee`, `optional`, `informational`, `chair`, `contact`; none given means `attendee`. A new participant has not answered
//! yet (`needs-action`, an answer is expected). An empty text means no participants. Whether the person exists in the directory is the
//! check of the form source (a person picker), not of this text parser.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeSet;

use fs_events::draft::{
    Attendee, Participant, ParticipationStatus, PersonArt, PersonRef, Reference, Roles,
};
use fs_kernel_interfaces::module::Refusal;
use fs_types::BasicValue;

use crate::args::bad;

/// The six role words, in the order of `Roles`.
pub const ROLE_WORDS: [&str; 6] = [
    "owner",
    "attendee",
    "optional",
    "informational",
    "chair",
    "contact",
];

fn roles_of(text: &str, line: usize) -> Result<Roles, Refusal> {
    let mut roles = Roles::default();
    for word in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let slot = match word {
            "owner" => &mut roles.owner,
            "attendee" => &mut roles.attendee,
            "optional" => &mut roles.optional,
            "informational" => &mut roles.informational,
            "chair" => &mut roles.chair,
            "contact" => &mut roles.contact,
            other => {
                return Err(bad(
                    "participants",
                    format!(
                        "line {line}: unknown role {other:?} (allowed: {})",
                        ROLE_WORDS.join(", ")
                    ),
                ));
            }
        };
        *slot = true;
    }
    if roles == Roles::default() {
        roles.attendee = true;
    }
    Ok(roles)
}

/// The most people one appointment takes: DATA (`data/limits.toml`, key `max-participants`), read from the file compiled in; a file that does not say it is a build error of the test, so the value is never a guess.
#[must_use]
pub fn max_participants() -> usize {
    include_str!("../data/limits.toml")
        .lines()
        .find_map(|l| l.strip_prefix("max-participants"))
        .and_then(|v| v.trim_start_matches([' ', '=']).trim().parse().ok())
        .unwrap_or(0)
}

/// The key of a participant inside the appointment: `p-` and the whole reference, every byte that is not a letter, a digit or `-` written as `_` and two hex digits, so two different references never share a key and one person always has the same key.
fn key_of(id: &str) -> String {
    use std::fmt::Write as _;
    let mut key = String::from("p-");
    for b in id.bytes() {
        if b.is_ascii_alphanumeric() || b == b'-' {
            key.push(char::from(b));
        } else {
            let _ = write!(key, "_{b:02x}");
        }
    }
    key
}

/// The participants a text names.
///
/// # Errors
/// A line without `<kind>:<id>`, an unknown kind or role, an id that is no reference, or the same person twice, with the line and the reason.
pub fn participants_of(text: &str) -> Result<Vec<Participant>, Refusal> {
    let limit = max_participants();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        if out.len() >= limit {
            return Err(bad(
                "participants",
                format!("line {line}: more than {limit} people (the limit is data/limits.toml)"),
            ));
        }
        let (who, roles) = raw.split_once(char::is_whitespace).unwrap_or((raw, ""));
        let (kind, id) = who.split_once(':').ok_or_else(|| {
            bad(
                "participants",
                format!("line {line}: expected <kind>:<id> (for example person:urn:uuid:...)"),
            )
        })?;
        let art = PersonArt::from_word(kind).ok_or_else(|| {
            bad(
                "participants",
                format!("line {line}: unknown kind {kind:?} (allowed: person, profile, group, organization)"),
            )
        })?;
        let id = Reference::parse(id.trim()).map_err(|e| {
            bad(
                "participants",
                format!("line {line}: {id:?} is no reference ({e:?})"),
            )
        })?;
        let key = key_of(&id.canonical());
        if !seen.insert(key.clone()) {
            return Err(bad(
                "participants",
                format!("line {line}: the same person twice"),
            ));
        }
        out.push(Participant {
            key,
            who: Attendee::Actor(PersonRef {
                id,
                art,
                abzug: None,
            }),
            roles: roles_of(roles, line)?,
            status: ParticipationStatus::NeedsAction,
            expect_reply: true,
            comment: None,
            send_to: Vec::new(),
            invited_by: None,
            delegated_to: Vec::new(),
            delegated_from: Vec::new(),
            schedule_sequence: 0,
            schedule_updated: None,
        });
    }
    Ok(out)
}

/// The text of participants, the inverse of [`participants_of`] (what an edit dialog starts with): one line each, `<kind>:<id> <roles>`;
/// a participant that is no person (a resource or a place) has no line here.
#[must_use]
pub fn participants_text(list: &[Participant]) -> String {
    list.iter()
        .filter_map(|p| match &p.who {
            Attendee::Actor(who) => {
                let roles: Vec<&str> = [
                    (p.roles.owner, "owner"),
                    (p.roles.attendee, "attendee"),
                    (p.roles.optional, "optional"),
                    (p.roles.informational, "informational"),
                    (p.roles.chair, "chair"),
                    (p.roles.contact, "contact"),
                ]
                .into_iter()
                .filter_map(|(on, word)| on.then_some(word))
                .collect();
                Some(format!(
                    "{}:{} {}",
                    who.art.word(),
                    who.id.canonical(),
                    roles.join(",")
                ))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The person a participant is, by the canonical text of the reference (`None` for a resource or a place).
fn person_of(p: &Participant) -> Option<String> {
    match &p.who {
        Attendee::Actor(who) => Some(who.id.canonical()),
        _ => None,
    }
}

/// The list `new` as the change of an appointment that has `old`. The text names persons only, so every participant of `old` that is no person (a room, a resource) is carried over unchanged, and an empty text removes the persons and nothing else. A person that is in both (matched by the reference, whatever key the appointment gave it; an import keeps the keys of its file) keeps what the appointment knows (its key, answer, comment, who invited, schedule sequence and time) and only the roles come from the text. A person that is not in `new` is gone.
#[must_use]
pub fn merged(old: &[Participant], new: Vec<Participant>) -> Vec<Participant> {
    let mut out: Vec<Participant> = new
        .into_iter()
        .map(|n| {
            let who = person_of(&n);
            match old.iter().find(|o| who.is_some() && person_of(o) == who) {
                Some(o) => Participant {
                    roles: n.roles,
                    ..o.clone()
                },
                None => n,
            }
        })
        .collect();
    out.extend(old.iter().filter(|o| person_of(o).is_none()).cloned());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "person:urn:uuid:00000000-0000-7000-8000-000000000001";

    #[test]
    fn a_person_in_both_lists_keeps_the_answer_and_takes_only_the_roles() {
        let mut old = participants_of(ID).unwrap();
        old[0].status = ParticipationStatus::Accepted;
        old[0].comment = Some("I bring cake".into());
        old[0].schedule_sequence = 3;
        let new = participants_of(&format!("{ID} chair")).unwrap();
        let got = merged(&old, new);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].status, ParticipationStatus::Accepted);
        assert_eq!(got[0].comment.as_deref(), Some("I bring cake"));
        assert_eq!(got[0].schedule_sequence, 3);
        assert!(
            got[0].roles.chair && !got[0].roles.attendee,
            "the roles are the new ones"
        );
    }

    #[test]
    fn an_imported_person_keeps_its_own_key_and_its_answer() {
        let mut old = participants_of(ID).unwrap();
        old[0].key = "1".into(); // the key a file brought
        old[0].status = ParticipationStatus::Declined;
        let got = merged(&old, participants_of(&format!("{ID} optional")).unwrap());
        assert_eq!(
            (got[0].key.as_str(), got[0].status),
            ("1", ParticipationStatus::Declined)
        );
        assert!(got[0].roles.optional);
    }

    #[test]
    fn rooms_and_resources_survive_a_people_update_and_an_empty_text() {
        let mut old = participants_of(ID).unwrap();
        let mut room = old[0].clone();
        room.key = "room-1".into();
        room.who = Attendee::Location(
            Reference::parse("urn:uuid:00000000-0000-7000-8000-0000000000aa").unwrap(),
        );
        let mut projector = room.clone();
        projector.key = "res-1".into();
        projector.who = Attendee::Resource(
            Reference::parse("urn:uuid:00000000-0000-7000-8000-0000000000bb").unwrap(),
        );
        old.push(room);
        old.push(projector);
        let same = merged(&old, participants_of(ID).unwrap());
        assert_eq!(same.len(), 3, "the person, the room and the resource");
        let none = merged(&old, participants_of("").unwrap());
        assert_eq!(none.len(), 2, "an empty text removes the persons only");
        assert!(none.iter().all(|p| person_of(p).is_none()));
    }

    #[test]
    fn the_limit_is_data_and_more_people_are_refused() {
        let max = max_participants();
        assert!(max > 0, "data/limits.toml names max-participants");
        let list: Vec<String> = (0..=max)
            .map(|n| format!("person:urn:uuid:00000000-0000-7000-8000-{n:012x}"))
            .collect();
        assert!(participants_of(&list[..max].join("\n")).is_ok());
        assert!(participants_of(&list.join("\n")).is_err());
    }

    #[test]
    fn a_person_who_is_new_starts_unanswered_and_one_who_is_gone_is_gone() {
        let old = participants_of(ID).unwrap();
        let other = "person:urn:uuid:00000000-0000-7000-8000-00000000000a";
        let got = merged(&old, participants_of(other).unwrap());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].status, ParticipationStatus::NeedsAction);
    }

    #[test]
    fn keys_never_collide_and_one_person_has_one_key() {
        assert_ne!(key_of("urn:uuid:a-b"), key_of("urn:uuid:a_b"));
        assert_ne!(key_of("https://x/u1"), key_of("urn:uuid:u1"));
        assert_eq!(key_of("urn:uuid:u1"), key_of("urn:uuid:u1"));
    }
}
