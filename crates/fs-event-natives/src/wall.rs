//! Wall-clock time in a zone: a point as text, the gap of a spring change, the offset of a moment.
//!
//! Pattern: Adapter over chrono-tz (the tz database) – never guesses: a zone the database does not know, or a local time that does
//! not exist, is a refusal with the field.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use chrono::{LocalResult, NaiveDate, NaiveDateTime, TimeZone as _};
use chrono_tz::Tz;
use fs_events::draft::{BasicValue as _, Date, LocalDateTime, Zone, ZoneKind};
use fs_kernel_interfaces::module::Refusal;

use crate::forms::refuse;

fn bad(field: &str, why: &str) -> Refusal {
    refuse("bad-arguments", 400, format!("{field}: {why}"))
}

/// The IANA zone of `zone`; a custom zone or an unknown name is refused.
fn tz_of(zone: &Zone) -> Result<Tz, Refusal> {
    if zone.kind() != ZoneKind::Iana {
        return Err(bad("zone", "only a zone of the tz database is taken here"));
    }
    zone.id()
        .parse::<Tz>()
        .map_err(|_| bad("zone", "is not a zone of the tz database"))
}

/// A date-time as text: RFC 3339 with an offset (moved to the wall time of `zone`) or a local `YYYY-MM-DDTHH:MM[:00]`. Seconds must be 0.
///
/// # Errors
/// Not a date-time, or the zone is not known; the field is `field`.
pub fn local_of(field: &str, text: &str, zone: &Zone) -> Result<NaiveDateTime, Refusal> {
    let text = text.trim();
    let n = if let Ok(with) = chrono::DateTime::parse_from_rfc3339(text) {
        with.with_timezone(&tz_of(zone)?).naive_local()
    } else {
        ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"]
            .iter()
            .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())
            .ok_or_else(|| {
                bad(
                    field,
                    "is a date-time as 2026-12-01T09:00:00 (with an offset or local)",
                )
            })?
    };
    if chrono::Timelike::second(&n) != 0 {
        return Err(bad(field, "has seconds: only whole minutes are taken"));
    }
    Ok(n)
}

/// A day as text: `YYYY-MM-DD`, or the day of a date-time.
///
/// # Errors
/// Not a day, with `field`.
pub fn day_of(field: &str, text: &str) -> Result<NaiveDate, Refusal> {
    let t = text.trim();
    NaiveDate::parse_from_str(t.get(..10).unwrap_or(t), "%Y-%m-%d")
        .map_err(|_| bad(field, "is a day as YYYY-MM-DD"))
}

/// The day of a value for an appointment that already is all-day (a drag sends midnight): `YYYY-MM-DD`, or that day at `00:00`
/// (with or without an offset; the day is the one written). Another time of day is refused, never dropped.
///
/// # Errors
/// Not a day or a date-time at midnight, with `field`.
pub fn whole_day_of(field: &str, text: &str) -> Result<NaiveDate, Refusal> {
    let t = text.trim();
    if t.len() == 10 {
        return day_of(field, t);
    }
    chrono::DateTime::parse_from_rfc3339(t)
        .map(|d| d.naive_local())
        .ok()
        .or_else(|| {
            ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"]
                .iter()
                .find_map(|f| NaiveDateTime::parse_from_str(t, f).ok())
        })
        .filter(|n| n.time() == chrono::NaiveTime::MIN)
        .map(|n| n.date())
        .ok_or_else(|| {
            bad(
                field,
                "this appointment is all-day: give a day (YYYY-MM-DD or at 00:00)",
            )
        })
}

/// The fs-types date of a day.
///
/// # Errors
/// Out of the range of the type.
pub fn date_of(d: NaiveDate) -> Result<Date, Refusal> {
    Date::parse(&d.format("%Y-%m-%d").to_string()).map_err(|_| bad("date", "is out of range"))
}

/// The fs-types wall time of a local date-time.
///
/// # Errors
/// Out of the range of the type.
pub fn wall_of(n: NaiveDateTime) -> Result<LocalDateTime, Refusal> {
    let t = chrono::Timelike::hour(&n);
    let m = chrono::Timelike::minute(&n);
    LocalDateTime::new(
        date_of(n.date())?,
        u8::try_from(t).unwrap_or(0),
        u8::try_from(m).unwrap_or(0),
        0,
    )
    .map_err(|_| bad("start", "no such date or time"))
}

/// Whether the wall time exists in `zone` (not in the gap of a spring change); the autumn double time is the first one.
///
/// # Errors
/// The time falls into a gap (never shifted silently), or the zone is not known; the field is `field`.
pub fn exists(field: &str, zone: &Zone, n: NaiveDateTime) -> Result<(), Refusal> {
    match tz_of(zone)?.from_local_datetime(&n) {
        LocalResult::None => Err(bad(
            field,
            "this time does not exist in the zone (the clock jumps over it)",
        )),
        _ => Ok(()),
    }
}

/// RFC 3339 `date-time` with the offset the zone has at that wall time (the first one at an autumn double time), `plus_minutes` later.
#[must_use]
pub fn rfc3339(zone: &Zone, date: Date, at: (u8, u8), plus_minutes: u32) -> Option<String> {
    let tz = tz_of(zone).ok()?;
    let n = NaiveDate::from_ymd_opt(date.year(), date.month().into(), date.day().into())?
        .and_hms_opt(at.0.into(), at.1.into(), 0)?;
    let start = tz.from_local_datetime(&n).earliest()?;
    let end = start + chrono::Duration::minutes(i64::from(plus_minutes));
    Some(end.to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
}

/// The exact seconds from the wall time `start` to the wall time `end` in `zone`, over the instants (a spring or autumn change
/// inside counts); `None` if a time does not exist or `end` is not after `start`.
#[must_use]
pub fn seconds_between(zone: &Zone, start: NaiveDateTime, end: NaiveDateTime) -> Option<i64> {
    let tz = tz_of(zone).ok()?;
    let a = tz.from_local_datetime(&start).earliest()?;
    let b = tz.from_local_datetime(&end).earliest()?;
    let s = (b - a).num_seconds();
    (s > 0).then_some(s)
}

/// The wall time in `zone` that is `days` calendar days and `seconds` exact seconds after the wall time `start`.
#[must_use]
pub fn wall_after(
    zone: &Zone,
    start: NaiveDateTime,
    days: i64,
    seconds: i64,
) -> Option<NaiveDateTime> {
    let tz = tz_of(zone).ok()?;
    let from = tz
        .from_local_datetime(&(start + chrono::Duration::days(days)))
        .earliest()?;
    Some((from + chrono::Duration::seconds(seconds)).naive_local())
}

/// The moment of a date-time as text (the forms of [`local_of`]) in `zone`, for a time span of a query; a day `YYYY-MM-DD` is its midnight.
///
/// # Errors
/// Not a date-time or a day, the zone is not known, or the time falls into a gap of the clock; the field is `field`.
pub fn moment_of(field: &str, text: &str, zone: &Zone) -> Result<fs_events::draft::Utc, Refusal> {
    let t = text.trim();
    let (local, tz) = if t.len() == 10 {
        (
            day_of(field, t)?.and_time(chrono::NaiveTime::MIN),
            tz_of(zone)?,
        )
    } else {
        (local_of(field, t, zone)?, tz_of(zone)?)
    };
    match tz.from_local_datetime(&local) {
        LocalResult::None => Err(bad(
            field,
            "this time does not exist in the zone (the clock jumps over it)",
        )),
        LocalResult::Single(m) | LocalResult::Ambiguous(m, _) => {
            Ok(fs_events::draft::Utc::from_millis(m.timestamp_millis()))
        }
    }
}
