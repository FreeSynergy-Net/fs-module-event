//! The time of an appointment from the arguments: start, end, zone and the whole-day flag.
//!
//! Pattern: Builder (the part of [`EventArgs`](crate::EventArgs) that makes the `When`) – wall times without an offset, a zone of its own (the call,
//! else the old one, else the default of the person), a whole day from midnight to midnight with no zone; every refusal names its field and its code.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use chrono::Duration;
use fs_events::draft::{Span, When, Zone};
use fs_interfaces::module::Refusal;
use fs_types::{BasicValue as _, TimeZoneName};

use crate::args::{EventArgs, bad};
use crate::args_parts::old_span;
use crate::wall::{coded, date_of, local_of, seconds_between, wall_of, whole_day_of};

impl EventArgs {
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
    pub(crate) fn when(
        &self,
        zone: Option<&Zone>,
        base: Option<&When>,
    ) -> Result<Option<When>, Refusal> {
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
}
