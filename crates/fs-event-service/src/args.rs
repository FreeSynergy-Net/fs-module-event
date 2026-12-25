//! The text arguments of `event.create` and `event.update`, and the appointment they build.
//!
//! Pattern: Builder – collects start, end, all-day, place and note from the text arguments (nothing else is taken, nothing twice)
//! and builds an `AppointmentDraft` or an `AppointmentPatch` in the zone it is given; an invalid value is a refusal with its field
//! and its reason, and nothing is written. Every value is text. The times are wall times (no offset); the zone is the argument `zone`, else the old one, else the default of the person (`DefaultZone`).
//! The fields are those the gestures of the calendar grid fill: `start`, `end`, `all-day`; an all-day `end` is the LAST day
//! (inclusive), JSCalendar gets `showWithoutTime` and a duration of whole days.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use chrono::Duration;
use fs_events::draft::{
    Appointment, AppointmentDraft, AppointmentPatch, ObjectId, Span, Status, TextType, When, Zone,
};
use fs_interfaces::module::{Invocation, Refusal};
use fs_types::{BasicValue as _, TimeZoneName};

use crate::args_parts::{calendar_of, collect, old_span, place, status_of, target};
use crate::forms::refuse;
use crate::wall::{coded, date_of, local_of, seconds_between, wall_of, whole_day_of};

/// The arguments `event.create` takes (the same list is in `catalog/commands.json`, a test holds them equal).
pub const CREATE_ARGS: [&str; 10] = [
    "title",
    "start",
    "end",
    "zone",
    "all-day",
    "location",
    "note",
    "calendar",
    "participants",
    "status",
];
/// The arguments `event.update` takes: the appointment and the same fields, all optional.
pub const UPDATE_ARGS: [&str; 10] = [
    "id",
    "title",
    "start",
    "end",
    "zone",
    "all-day",
    "location",
    "note",
    "participants",
    "status",
];
/// The arguments `event.delete` takes.
pub const DELETE_ARGS: [&str; 1] = ["id"];

pub(crate) fn bad(field: &str, why: impl std::fmt::Display) -> Refusal {
    refuse("bad-arguments", 400, format!("{field}: {why}"))
}

/// What a call gave: the values by name (`None` = the field is not given), checked by `build_*`.
#[derive(Debug, Default)]
pub struct EventArgs {
    /// The appointment of an update or delete (`id` argument, or the record).
    pub id: Option<ObjectId>,
    title: Option<String>,
    start: Option<String>,
    end: Option<String>,
    zone: Option<String>,
    all_day: Option<String>,
    location: Option<String>,
    note: Option<String>,
    calendar: Option<String>,
    participants: Option<String>,
    status: Option<String>,
}

impl EventArgs {
    /// The arguments of `c` for a command that takes `allowed`.
    ///
    /// # Errors
    /// An argument that is not allowed or comes twice, or an id that is none.
    pub fn collect(c: &Invocation, allowed: &[&str]) -> Result<Self, Refusal> {
        let mut got = collect(&c.args, allowed)?;
        let id = target(c, got.get("id"))?;
        Ok(Self {
            id,
            title: got.remove("title"),
            start: got.remove("start"),
            end: got.remove("end"),
            zone: got.remove("zone"),
            all_day: got.remove("all-day"),
            location: got.remove("location"),
            note: got.remove("note"),
            calendar: got.remove("calendar"),
            participants: got.remove("participants"),
            status: got.remove("status"),
        })
    }

    /// Whether the call changes nothing (no field).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        [
            &self.title,
            &self.start,
            &self.end,
            &self.zone,
            &self.all_day,
            &self.location,
            &self.note,
            &self.participants,
            &self.status,
        ]
        .iter()
        .all(|v| v.is_none())
    }

    fn title(&self) -> Result<Option<String>, Refusal> {
        match self.title.as_deref().map(str::trim) {
            Some("") => Err(bad("title", "must not be empty")),
            other => Ok(other.map(str::to_owned)),
        }
    }

    /// Whether the flag is given and true (`true`, `1`, `yes`); an empty or `false` is false; anything else is refused.
    fn flag(&self) -> Result<Option<bool>, Refusal> {
        match self
            .all_day
            .as_deref()
            .map(|t| t.trim().to_ascii_lowercase())
            .as_deref()
        {
            None => Ok(None),
            Some("true" | "1" | "yes") => Ok(Some(true)),
            Some("" | "false" | "0" | "no") => Ok(Some(false)),
            Some(_) => Err(bad("all-day", "is true or false")),
        }
    }

    /// The zone the call names: a checked IANA name (`time-zone.spelling`, `time-zone.unknown`, ...); `None` when the call names none.
    fn zone_arg(&self) -> Result<Option<Zone>, Refusal> {
        let Some(text) = self.zone.as_deref() else {
            return Ok(None);
        };
        let name = TimeZoneName::parse(text).map_err(|e| {
            coded(
                "zone",
                e.code(),
                "is a zone of the tz database, as Europe/Berlin",
            )
        })?;
        Zone::iana(name.name()).map(Some).map_err(|e| {
            coded(
                "zone",
                e.code(),
                "is a zone of the tz database, as Europe/Berlin",
            )
        })
    }

    /// The `When` of the given start, end, zone and flag; `zone` is the default of the person, `base` the old time of an appointment (what is
    /// not given stays). The zone of a timed time is the one the call names, else the old one, else the default.
    fn when(&self, zone: Option<&Zone>, base: Option<&When>) -> Result<Option<When>, Refusal> {
        let flag = self.flag()?;
        let named = self.zone_arg()?;
        if self.start.is_none() && self.end.is_none() && flag.is_none() && named.is_none() {
            return Ok(None);
        }
        let old_zone = match base {
            Some(When::Timed { zone, .. }) => Some(zone),
            _ => None,
        };
        let zone = named.as_ref().or(old_zone).or(zone);
        let all_day = flag.unwrap_or(matches!(base, Some(When::AllDay { .. })));
        if all_day && named.is_some() {
            return Err(coded(
                "zone",
                "time.zone-on-whole-day",
                "a whole day has no zone: it is the same day everywhere",
            ));
        }
        let old = base.and_then(old_span);
        let need = |f: &str| bad(f, "is missing");
        if all_day {
            // a timed one that becomes all-day keeps its days; the values of a whole day are wall times at midnight
            let read = whole_day_of;
            let day = |f, t: &Option<String>, i: usize| -> Result<_, Refusal> {
                match t {
                    Some(t) => read(f, t),
                    None => old
                        .map(|(a, b)| {
                            // only an old all-day appointment ends at the midnight AFTER its last day
                            let cut =
                                i64::from(i == 1 && matches!(base, Some(When::AllDay { .. })));
                            [a, b][i].date() - Duration::days(cut)
                        })
                        .ok_or_else(|| need(f)),
                }
            };
            let (first, last) = (day("start", &self.start, 0)?, day("end", &self.end, 1)?);
            if last < first {
                return Err(bad("end", "must not be before start (the last day counts)"));
            }
            let days = u32::try_from((last - first).num_days() + 1)
                .map_err(|_| bad("end", "is too far from start"))?;
            return Ok(Some(When::AllDay {
                first: date_of(first)?,
                days,
            }));
        }
        let zone = zone.ok_or_else(|| {
            bad(
                "zone",
                "a timed event needs a zone: give one, or set fs.time.zone",
            )
        })?;
        let point = |f, t: &Option<String>, i: usize| match t {
            Some(t) => local_of(f, t),
            None => old.map(|(a, b)| [a, b][i]).ok_or_else(|| need(f)),
        };
        let (start, end) = (point("start", &self.start, 0)?, point("end", &self.end, 1)?);
        if end <= start {
            return Err(bad("end", "must be after start"));
        }
        let seconds = seconds_between(zone, start, end)
            .and_then(|s| u32::try_from(s).ok())
            .ok_or_else(|| bad("end", "is too far from start"))?;
        Ok(Some(When::Timed {
            start: wall_of(start)?,
            zone: zone.clone(),
            length: Span { days: 0, seconds },
            end_zone: None,
            zone_assumed: false,
        }))
    }

    /// The new appointment in the calendar the call names, else in `calendar`; title, start and end are required.
    ///
    /// # Errors
    /// A required field is missing or a value is invalid, with the field and the reason.
    pub fn build_draft(
        &self,
        calendar: ObjectId,
        zone: Option<&Zone>,
    ) -> Result<AppointmentDraft, Refusal> {
        let calendar = calendar_of(self.calendar.as_deref())?.unwrap_or(calendar);
        let title = self.title()?.ok_or_else(|| bad("title", "is missing"))?;
        if self.start.is_none() || self.end.is_none() {
            return Err(bad(
                if self.start.is_none() { "start" } else { "end" },
                "is missing",
            ));
        }
        let when = self
            .when(zone, None)?
            .ok_or_else(|| bad("start", "is missing"))?;
        let mut rest = AppointmentPatch::default();
        self.fill(&mut rest);
        rest.status = status_of(self.status.as_deref())?;
        self.fill_participants(&mut rest, &[])?;
        Ok(AppointmentDraft {
            calendar,
            uid: None,
            title,
            when,
            rest,
        })
    }

    /// The change of `old`: only the given fields; the time keeps what is not given. At least one field is needed.
    ///
    /// # Errors
    /// No field, or a value is invalid, with the field and the reason.
    pub fn build_patch(
        &self,
        old: &Appointment,
        zone: Option<&Zone>,
    ) -> Result<AppointmentPatch, Refusal> {
        if self.is_empty() {
            return Err(refuse(
                "bad-arguments",
                400,
                "the change names no field (title, start, end, all-day, location, note, participants, status)",
            ));
        }
        let mut patch = AppointmentPatch {
            title: self.title()?,
            when: self.when(zone, Some(&old.when))?,
            ..AppointmentPatch::default()
        };
        self.fill(&mut patch);
        patch.status = status_of(self.status.as_deref())?;
        self.fill_participants(&mut patch, &old.participants)?;
        if patch.status == Some(Status::Cancelled) && old.status != Status::Cancelled {
            // the people are told by the sequence: every participant's schedule sequence goes one up (RFC 5546 SEQUENCE), once, at the change to cancelled
            let mut people = patch
                .participants
                .take()
                .unwrap_or_else(|| old.participants.clone());
            for p in &mut people {
                p.schedule_sequence += 1;
            }
            patch.participants = Some(people);
        }
        Ok(patch)
    }

    /// Place and note (an empty text removes it).
    fn fill(&self, patch: &mut AppointmentPatch) {
        if let Some(name) = self.location.as_deref().map(str::trim) {
            patch.locations = Some(if name.is_empty() {
                Vec::new()
            } else {
                vec![place(name)]
            });
        }
        if let Some(note) = &self.note {
            patch.description = Some((note.clone(), TextType::Plain));
        }
    }

    /// The participants the call names (an empty text removes them all); none given leaves them as they are.
    fn fill_participants(
        &self,
        patch: &mut AppointmentPatch,
        old: &[fs_events::draft::Participant],
    ) -> Result<(), Refusal> {
        if let Some(text) = &self.participants {
            patch.participants = Some(crate::args_people::merged(
                old,
                crate::args_people::participants_of(text)?,
            ));
        }
        Ok(())
    }
}
