//! The records of the module: an appointment as a record of the form `bars-in-time` or `single-record`.
//!
//! Pattern: Adapter (Projection) – the appointments of the port as `RecordView`s by the field names of `catalog/forms.json`; the
//! module delivers the superset in standard values: a time is RFC 3339 `date-time` with the offset of the zone of the appointment,
//! an all-day appointment is `full-date` (RFC 3339) and `allDay` is `true`; a floating time is placed in the zone of the viewer.

use std::collections::HashMap;

use fs_event::codec::id_text;
use fs_events::draft::{Appointment, AppointmentSummary, BasicValue as _, ObjectId, When, Zone};
use fs_interfaces::module::{RecordView, Value};

use crate::wall::rfc3339;

/// The record id of an appointment: `urn:uuid:<uuid>`.
#[must_use]
pub fn record_id(id: ObjectId) -> String {
    format!("urn:uuid:{}", id_text(id))
}

/// The names of the calendars by id (the lane of a bar).
pub type CalendarNames = HashMap<ObjectId, String>;

fn value(path: &str, text: impl AsRef<str>) -> Value {
    Value::new(path, text.as_ref())
}

/// `start` and `end` of a time (`all_day` = the days as `full-date`), in `view` for a floating one.
fn span(when: &When, view: Option<&Zone>) -> Option<(String, String, bool)> {
    match when {
        When::Timed {
            start,
            zone,
            length,
            ..
        } => {
            let at = (start.hour(), start.minute());
            let plus = length.days * 24 * 60 + length.seconds / 60;
            Some((
                rfc3339(zone, start.date(), at, 0)?,
                rfc3339(zone, start.date(), at, plus)?,
                false,
            ))
        }
        When::Floating { start, length } => {
            let at = (start.hour(), start.minute());
            let plus = length.days * 24 * 60 + length.seconds / 60;
            Some((
                rfc3339(view?, start.date(), at, 0)?,
                rfc3339(view?, start.date(), at, plus)?,
                false,
            ))
        }
        When::AllDay { first, days } => {
            let last = first.plus_days(i64::from(*days))?;
            Some((first.canonical(), last.canonical(), true))
        }
    }
}

/// The record of the bars for one appointment (`may` is set by the caller).
#[must_use]
pub fn bar(a: &AppointmentSummary, calendars: &CalendarNames, view: Option<&Zone>) -> RecordView {
    let mut view_record = RecordView::default();
    view_record.id = record_id(a.id);
    let mut values = vec![value("title", &a.title)];
    if let Some((start, end, all_day)) = span(&a.when, view) {
        values.push(value("start", start));
        values.push(value("end", end));
        values.push(value("allDay", all_day.to_string()));
    }
    if let Some(name) = calendars.get(&a.calendar) {
        values.push(value("calendar", name));
    }
    view_record.values = values;
    view_record
}

/// The record of the single record: the values an edit dialog starts with (`start`, `end`, `allDay`, `zone`, `location`, `note`); the
/// end of an all-day appointment is its LAST day (inclusive), as the gestures of the calendar grid give it.
#[must_use]
pub fn whole(a: &Appointment, calendars: &CalendarNames, view: Option<&Zone>) -> RecordView {
    let mut record = RecordView::default();
    record.id = record_id(a.id);
    let mut values = vec![value("title", &a.title)];
    if let Some((start, end, all_day)) = span(&a.when, view) {
        let end = if all_day {
            match &a.when {
                When::AllDay { first, days } => first
                    .plus_days(i64::from(*days) - 1)
                    .map_or(end, |d| d.canonical()),
                _ => end,
            }
        } else {
            end
        };
        values.push(value("start", start));
        values.push(value("end", end));
        values.push(value("allDay", all_day.to_string()));
    }
    if let When::Timed { zone, .. } = &a.when {
        values.push(value("zone", zone.id()));
    }
    if let Some(place) = a.locations.first() {
        values.push(value("location", &place.name));
    }
    if !a.description.is_empty() {
        values.push(value("note", &a.description));
    }
    if let Some(name) = calendars.get(&a.calendar) {
        values.push(value("calendar", name));
    }
    record.values = values;
    record
}
