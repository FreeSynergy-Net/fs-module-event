//! Small helpers of the builder: the wall times of an old appointment and the one place of an appointment.
//!
//! Pattern: Adapter – the typed `When` and `Location` of the port as plain wall times and back.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use chrono::{Duration, NaiveDateTime};

use crate::wall::wall_after;
use fs_events::draft::{Location, ObjectId, When};
use fs_interfaces::module::Refusal;

/// The start and the end of an appointment as wall times (an all-day one: midnight of the first day and of the day after the last).
pub(crate) type Span2 = (NaiveDateTime, NaiveDateTime);

/// The wall times of an old appointment (a floating one has no zone of its own and is not edited by time).
pub(crate) fn old_span(when: &When) -> Option<Span2> {
    let naive = |l: fs_events::draft::LocalDateTime| {
        chrono::NaiveDate::from_ymd_opt(
            l.date().year(),
            l.date().month().into(),
            l.date().day().into(),
        )?
        .and_hms_opt(l.hour().into(), l.minute().into(), 0)
    };
    match when {
        When::Timed {
            start,
            length,
            zone,
            ..
        } => {
            let s = naive(*start)?;
            let e = wall_after(zone, s, i64::from(length.days), i64::from(length.seconds))?;
            Some((s, e))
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
pub(crate) fn place(name: &str) -> Location {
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

/// The calendar a text names (bare uuid or `urn:uuid:...`); empty or none names none.
///
/// # Errors
/// The text is no id.
pub(crate) fn calendar_of(text: Option<&str>) -> Result<Option<ObjectId>, Refusal> {
    let Some(t) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    fs_module_event::codec::parse_id(t.strip_prefix("urn:uuid:").unwrap_or(t))
        .map(Some)
        .ok_or_else(|| crate::args::bad("calendar", "is no id (urn:uuid:...)"))
}
