//! The own calendar of the person: made once, at the start.
//!
//! Pattern: Lazy Initialization (bootstrap) – the first start makes the one thing every appointment needs (a calendar of the owner),
//! every later start finds it and writes nothing; both are told in the log (a function the caller gives).

use fs_events::draft::{Appointments, CalendarInfo, CalendarSource, Error, PersonRef, Trash, Zone};

/// The name of the calendar made at the first start.
pub const OWN_CALENDAR: &str = "Calendar";

/// The own calendar of `me`: among the calendars that are `Own`, owned by `me` and not in the trash, the OLDEST, i.e. the one with the
/// smallest id (an id is a `UUIDv7`, its first bits are the time of the making). The choice does not depend on the name or the order of
/// the list, so `calendar.rename` and a calendar made later (`calendar.create`) never move it. Or a new one with `zone` (if known) as its default
/// zone. Returns it and whether it was made now.
///
/// # Errors
/// The provider fails: the service does not start.
pub async fn ensure_own_calendar<A: Appointments + ?Sized>(
    appointments: &A,
    me: &PersonRef,
    zone: Option<&Zone>,
    log: &dyn Fn(&str),
) -> Result<(CalendarInfo, bool), Error> {
    let found = appointments
        .calendars(Trash::Exclude)
        .await?
        .into_iter()
        .filter(|c| c.source == CalendarSource::Own && &c.owner == me)
        .min_by_key(|c| c.id);
    if let Some(c) = found {
        log(&format!("own calendar {:?} found, nothing written", c.name));
        return Ok((c, false));
    }
    let made = appointments
        .create_calendar(OWN_CALENDAR, None, zone.cloned(), None)
        .await?;
    log(&format!(
        "own calendar {:?} made for the first start",
        made.name
    ));
    Ok((made, true))
}
