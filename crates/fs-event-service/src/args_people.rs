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
use fs_interfaces::module::Refusal;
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

/// The key of a participant inside the appointment: stable for one person (`p-` and the tail of the reference), so a second send of the same list changes nothing.
fn key_of(id: &str) -> String {
    let tail: String = id
        .rsplit(['/', ':'])
        .next()
        .unwrap_or(id)
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    format!("p-{tail}")
}

/// The participants a text names.
///
/// # Errors
/// A line without `<kind>:<id>`, an unknown kind or role, an id that is no reference, or the same person twice, with the line and the reason.
pub fn participants_of(text: &str) -> Result<Vec<Participant>, Refusal> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, raw) in text.lines().enumerate() {
        let line = i + 1;
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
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
        let key = key_of(id);
        let id = Reference::parse(id).map_err(|e| {
            bad(
                "participants",
                format!("line {line}: {id:?} is no reference ({e:?})"),
            )
        })?;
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
