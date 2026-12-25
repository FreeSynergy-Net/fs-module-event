//! Wall-clock time in a zone: a point as text, the gap of a spring change, the offset of a moment.
//!
//! Pattern: Adapter over chrono-tz (the tz database) – never guesses: a zone the database does not know, or a local time that does
//! not exist, is a refusal with the field.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use chrono::{LocalResult, NaiveDate, NaiveDateTime, Offset as _, TimeZone as _};
use chrono_tz::Tz;
use fs_events::draft::{BasicValue as _, Date, LocalDateTime, Zone, ZoneKind};
use fs_interfaces::module::Refusal;

use crate::forms::refuse;

fn bad(field: &str, why: &str) -> Refusal {
    refuse("bad-arguments", 400, format!("{field}: {why}"))
}

/// A refusal with its own code as a word of the wire (`time.has-offset` is said `time-has-offset`: a kind of a refusal has no dot).
pub(crate) fn coded(field: &str, code: &str, why: &str) -> Refusal {
    refuse(&code.replace('.', "-"), 400, format!("{field}: {why}"))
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

/// A wall time as text: `YYYY-MM-DDTHH:MM[:00]`, no offset and no `Z` (an instant is refused with its own code, never cut to wall time).
///
/// # Errors
/// `time.has-offset` for a value with an offset or `Z`; `bad-arguments` for anything that is not a wall time or has seconds.
pub fn local_of(field: &str, text: &str) -> Result<NaiveDateTime, Refusal> {
    let text = text.trim();
    if chrono::DateTime::parse_from_rfc3339(text).is_ok() {
        return Err(coded(
            field,
            "time.has-offset",
            "is a wall time (2026-12-01T09:00:00) without an offset or Z: the zone is a field of its own",
        ));
    }
    let n = ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(text, f).ok())
        .ok_or_else(|| bad(field, "is a wall time as 2026-12-01T09:00:00"))?;
    if chrono::Timelike::second(&n) != 0 {
        return Err(bad(field, "has seconds: only whole minutes are taken"));
    }
    Ok(n)
}

/// A time of a query span (`from`, `to`): an instant with an offset (moved to the wall time of `zone`) or a wall time; seconds must be 0.
fn span_local_of(field: &str, text: &str, zone: &Zone) -> Result<NaiveDateTime, Refusal> {
    let text = text.trim();
    if let Ok(with) = chrono::DateTime::parse_from_rfc3339(text) {
        let n = with.with_timezone(&tz_of(zone)?).naive_local();
        if chrono::Timelike::second(&n) != 0 {
            return Err(bad(field, "has seconds: only whole minutes are taken"));
        }
        return Ok(n);
    }
    local_of(field, text)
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

/// The day of a whole-day value: a wall time at midnight, `YYYY-MM-DDT00:00[:00]`. Any other time of day, a date alone, or a value with an
/// offset is refused with its code, never cut.
///
/// # Errors
/// `time.has-offset`, or `time.not-midnight` (not a wall time at midnight), with `field`.
pub fn whole_day_of(field: &str, text: &str) -> Result<NaiveDate, Refusal> {
    let t = text.trim();
    if chrono::DateTime::parse_from_rfc3339(t).is_ok() {
        return Err(coded(
            field,
            "time.has-offset",
            "is a whole day: a wall time at midnight (2026-12-01T00:00:00) without an offset or Z",
        ));
    }
    ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|f| NaiveDateTime::parse_from_str(t, f).ok())
        .filter(|n| n.time() == chrono::NaiveTime::MIN)
        .map(|n| n.date())
        .ok_or_else(|| {
            coded(
                field,
                "time.not-midnight",
                "is a whole day: a wall time at midnight as 2026-12-01T00:00:00",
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

/// The instant of a wall time in `tz`: a time in the gap of a spring change moves forward by the gap (the offset from before the gap, RFC 5545
/// 3.3.5); a time that happens twice takes the earlier offset.
fn instant_of(tz: Tz, n: &NaiveDateTime) -> Option<chrono::DateTime<Tz>> {
    match tz.from_local_datetime(n) {
        LocalResult::Single(m) | LocalResult::Ambiguous(m, _) => Some(m),
        LocalResult::None => {
            let before = tz
                .from_local_datetime(&(*n - chrono::Duration::hours(24)))
                .earliest()?;
            let offset = before.offset().fix().local_minus_utc();
            Some(tz.from_utc_datetime(&(*n - chrono::Duration::seconds(i64::from(offset)))))
        }
    }
}

/// The exact seconds from the wall time `start` to the wall time `end` in `zone`, over the instants (a spring or autumn change
/// inside counts); `None` if a time does not exist or `end` is not after `start`.
#[must_use]
pub fn seconds_between(zone: &Zone, start: NaiveDateTime, end: NaiveDateTime) -> Option<i64> {
    let tz = tz_of(zone).ok()?;
    let a = instant_of(tz, &start)?;
    let b = instant_of(tz, &end)?;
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
    let from = instant_of(tz, &(start + chrono::Duration::days(days)))?;
    Some((from + chrono::Duration::seconds(seconds)).naive_local())
}

/// The moment of a time of a query span (an instant with an offset or a wall time) in `zone`, for a time span of a query; a day `YYYY-MM-DD` is its midnight.
///
/// # Errors
/// Not a date-time or a day, or the zone is not known; the field is `field`.
pub fn moment_of(field: &str, text: &str, zone: &Zone) -> Result<fs_events::draft::Utc, Refusal> {
    let t = text.trim();
    let (local, tz) = if t.len() == 10 {
        (
            day_of(field, t)?.and_time(chrono::NaiveTime::MIN),
            tz_of(zone)?,
        )
    } else {
        (span_local_of(field, t, zone)?, tz_of(zone)?)
    };
    let m = instant_of(tz, &local).ok_or_else(|| bad(field, "is not a time of this zone"))?;
    Ok(fs_events::draft::Utc::from_millis(m.timestamp_millis()))
}

/// A wall time as the kind says it: `YYYY-MM-DDTHH:MM:SS`, no offset.
#[must_use]
pub fn wall_text(n: &NaiveDateTime) -> String {
    n.format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// RFC 3339 `date-time` with the offset the zone has at that wall time (a time in the gap moves forward by the gap, a time that happens
/// twice takes the earlier offset), `plus_minutes` later: the instant of the art `time` of a form.
#[must_use]
pub fn rfc3339(zone: &Zone, date: Date, at: (u8, u8), plus_minutes: u32) -> Option<String> {
    let tz = tz_of(zone).ok()?;
    let n = NaiveDate::from_ymd_opt(date.year(), date.month().into(), date.day().into())?
        .and_hms_opt(at.0.into(), at.1.into(), 0)?;
    let start = instant_of(tz, &n)?;
    let end = start + chrono::Duration::minutes(i64::from(plus_minutes));
    Some(end.to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
}
