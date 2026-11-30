//! The text arguments of `event.create` and `event.update`, and the appointment they build.
//!
//! Pattern: Builder – collects start, end, all-day, place and note from the text arguments (nothing else is taken, nothing twice)
//! and builds an `AppointmentDraft` or an `AppointmentPatch` in the zone it is given; an invalid value is a refusal with its field
//! and its reason, and nothing is written. Every value is text. Deviation: the zone is no argument (it comes from `DefaultZone`).
//! The fields are those the gestures of the calendar grid fill: `start`, `end`, `all-day`; an all-day `end` is the LAST day
//! (inclusive), JSCalendar gets `showWithoutTime` and a duration of whole days.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use chrono::{Duration, NaiveDateTime};
use fs_event::codec::parse_id;
use fs_events::draft::{
    Appointment, AppointmentDraft, AppointmentPatch, Location, ObjectId, Span, TextType, When, Zone,
};
use fs_interfaces::module::{Invocation, Refusal, Value};

use crate::forms::refuse;
use crate::wall::{date_of, day_of, exists, local_of, wall_of};

/// The arguments `event.create` takes (the same list is in `catalog/commands.json`, a test holds them equal).
pub const CREATE_ARGS: [&str; 6] = ["title", "start", "end", "all-day", "location", "note"];
/// The arguments `event.update` takes: the appointment and the same fields, all optional.
pub const UPDATE_ARGS: [&str; 7] = ["id", "title", "start", "end", "all-day", "location", "note"];
/// The arguments `event.delete` takes.
pub const DELETE_ARGS: [&str; 1] = ["id"];

fn bad(field: &str, why: impl std::fmt::Display) -> Refusal {
    refuse("bad-arguments", 400, format!("{field}: {why}"))
}

/// The text values by path; a path that is not in `allowed` or that comes twice is refused with the reason, never dropped.
fn collect(args: &[Value], allowed: &[&str]) -> Result<BTreeMap<String, String>, Refusal> {
    let mut got = BTreeMap::new();
    for a in args {
        if !allowed.contains(&a.path.as_str()) {
            return Err(bad(
                &a.path,
                format!("unknown argument (allowed: {})", allowed.join(", ")),
            ));
        }
        if got.insert(a.path.clone(), a.text.clone()).is_some() {
            return Err(bad(&a.path, "given twice"));
        }
    }
    Ok(got)
}

/// The appointment `record` or the argument `id` names (the same one, bare uuid or `urn:uuid:`); none is `None`.
///
/// # Errors
/// Both name different appointments, or one is no id.
pub fn target(c: &Invocation, id: Option<&String>) -> Result<Option<ObjectId>, Refusal> {
    let of = |t: &str| {
        let bare = t.strip_prefix("urn:uuid:").unwrap_or(t);
        parse_id(bare).ok_or_else(|| {
            refuse(
                "unknown-record",
                404,
                format!("no appointment {t:?} (an id is urn:uuid:...)"),
            )
        })
    };
    let given = |t: Option<&str>| t.filter(|t| !t.is_empty()).map(of).transpose();
    match (given(c.record.as_deref())?, given(id.map(String::as_str))?) {
        (Some(r), Some(a)) if r != a => {
            Err(bad("id", "`record` and `id` name different appointments"))
        }
        (r, a) => Ok(r.or(a)),
    }
}

/// What a call gave: the values by name (`None` = the field is not given), checked by `build_*`.
#[derive(Debug, Default)]
pub struct EventArgs {
    /// The appointment of an update or delete (`id` argument, or the record).
    pub id: Option<ObjectId>,
    title: Option<String>,
    start: Option<String>,
    end: Option<String>,
    all_day: Option<String>,
    location: Option<String>,
    note: Option<String>,
}

/// The start and the end of an appointment as wall times (an all-day one: midnight of the first day and of the day after the last).
type Span2 = (NaiveDateTime, NaiveDateTime);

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
            all_day: got.remove("all-day"),
            location: got.remove("location"),
            note: got.remove("note"),
        })
    }

    /// Whether the call changes nothing (no field).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        [
            &self.title,
            &self.start,
            &self.end,
            &self.all_day,
            &self.location,
            &self.note,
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

    /// The `When` of the given start, end and flag in `zone`; `base` is the old time of an appointment (what is not given stays).
    fn when(&self, zone: Option<&Zone>, base: Option<&When>) -> Result<Option<When>, Refusal> {
        let flag = self.flag()?;
        if self.start.is_none() && self.end.is_none() && flag.is_none() {
            return Ok(None);
        }
        let old_zone = match base {
            Some(When::Timed { zone, .. }) => Some(zone),
            _ => None,
        };
        let zone = old_zone.or(zone);
        let all_day = flag.unwrap_or(matches!(base, Some(When::AllDay { .. })));
        let old = base.and_then(old_span);
        let need = |f: &str| bad(f, "is missing");
        if all_day {
            let day = |f, t: &Option<String>, i: usize| -> Result<_, Refusal> {
                match t {
                    Some(t) => day_of(f, t),
                    None => old
                        .map(|(a, b)| {
                            [a, b][i].date()
                                - Duration::days(i64::from(i32::try_from(i).unwrap_or(0)))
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
        let zone = zone.ok_or_else(|| bad("zone", "no zone for a new time: set fs.time.zone"))?;
        let point = |f, t: &Option<String>, i: usize| match t {
            Some(t) => local_of(f, t, zone),
            None => old.map(|(a, b)| [a, b][i]).ok_or_else(|| need(f)),
        };
        let (start, end) = (point("start", &self.start, 0)?, point("end", &self.end, 1)?);
        if end <= start {
            return Err(bad("end", "must be after start"));
        }
        exists("start", zone, start)?;
        exists("end", zone, end)?;
        let seconds = u32::try_from((end - start).num_seconds())
            .map_err(|_| bad("end", "is too far from start"))?;
        Ok(Some(When::Timed {
            start: wall_of(start)?,
            zone: zone.clone(),
            length: Span { days: 0, seconds },
            end_zone: None,
            zone_assumed: false,
        }))
    }

    /// The new appointment in `calendar`; title, start and end are required.
    ///
    /// # Errors
    /// A required field is missing or a value is invalid, with the field and the reason.
    pub fn build_draft(
        &self,
        calendar: ObjectId,
        zone: Option<&Zone>,
    ) -> Result<AppointmentDraft, Refusal> {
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
                "the change names no field (title, start, end, all-day, location, note)",
            ));
        }
        let mut patch = AppointmentPatch {
            title: self.title()?,
            when: self.when(zone, Some(&old.when))?,
            ..AppointmentPatch::default()
        };
        self.fill(&mut patch);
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
}

/// The wall times of an old appointment (a floating one has no zone of its own and is not edited by time).
fn old_span(when: &When) -> Option<Span2> {
    let naive = |l: fs_events::draft::LocalDateTime| {
        chrono::NaiveDate::from_ymd_opt(
            l.date().year(),
            l.date().month().into(),
            l.date().day().into(),
        )?
        .and_hms_opt(l.hour().into(), l.minute().into(), 0)
    };
    match when {
        When::Timed { start, length, .. } => {
            let s = naive(*start)?;
            Some((
                s,
                s + Duration::days(i64::from(length.days))
                    + Duration::seconds(i64::from(length.seconds)),
            ))
        }
        When::AllDay { first, days } => {
            let s = chrono::NaiveDate::from_ymd_opt(
                first.year(),
                first.month().into(),
                first.day().into(),
            )?
            .and_hms_opt(0, 0, 0)?;
            Some((s, s + Duration::days(i64::from(*days))))
        }
        When::Floating { .. } => None,
    }
}

/// The one place of an appointment: key `1`, only its name (JSCalendar `locations`, RFC 8984 section 4.2.5).
fn place(name: &str) -> Location {
    Location {
        key: "1".into(),
        name: name.into(),
        description: None,
        types: Vec::new(),
        coordinates: None,
        zone: None,
        relative_to: None,
        place: None,
    }
}
