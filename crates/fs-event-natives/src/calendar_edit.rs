//! The calendar commands that change a calendar: `calendar.rename` and `calendar.delete`.
//!
//! Pattern: Command (one method per command over the port `Appointments`, as `calendar_cmds.rs`) – a calendar is named by `id` or
//! `record` (as `event.delete`), the port is asked with the revision read just before. Deviation: the model of the provider lets
//! every calendar of the owner go to the trash; this module does not: the own calendar (`EventCore::calendar`, the one new
//! appointments go to without the parameter `calendar`) is refused with `forbidden` 403, so there is always a place for an
//! appointment. A deleted calendar goes to the trash with its appointments (as `event.delete`), the question before it is in
//! `commands.json`. `restore_calendar` has no command yet (card).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_events::draft::{Appointments, CalendarInfo, CalendarPatch, ObjectId, Trash};
use fs_kernel_interfaces::module::{Applied, Invocation, Refusal};

use crate::args::bad;
use crate::args_parts::collect;
use crate::core::EventCore;
use crate::errors::{no_expect, refusal_of};
use crate::forms::refuse;
use crate::rows::record_id;

/// `calendar.rename`: the title and/or the colour of a calendar.
pub const COMMAND_CALENDAR_RENAME: &str = "calendar.rename";
/// `calendar.delete`: a calendar into the trash, with its appointments.
pub const COMMAND_CALENDAR_DELETE: &str = "calendar.delete";
/// The arguments `calendar.rename` takes (the same list is in `catalog/commands.json`, a test holds them equal).
pub const CALENDAR_RENAME_ARGS: [&str; 3] = ["id", "title", "color"];
/// The arguments `calendar.delete` takes.
pub const CALENDAR_DELETE_ARGS: [&str; 1] = ["id"];

/// The calendar the call names (`record` and/or `id`, both the same if both are given).
fn named(c: &Invocation, id: Option<&String>) -> Result<ObjectId, Refusal> {
    let of = |t: &str| {
        let t = t.trim();
        fs_module_event::codec::parse_id(t.strip_prefix("urn:uuid:").unwrap_or(t)).ok_or_else(
            || {
                refuse(
                    "unknown-record",
                    404,
                    format!("no calendar {t:?} (an id is urn:uuid:...)"),
                )
            },
        )
    };
    let given = |t: Option<&str>| t.filter(|t| !t.trim().is_empty()).map(of).transpose();
    match (given(c.record.as_deref())?, given(id.map(String::as_str))?) {
        (Some(r), Some(a)) if r != a => {
            Err(bad("id", "`record` and `id` name different calendars"))
        }
        (r, a) => r
            .or(a)
            .ok_or_else(|| bad("id", "is missing (or the record)")),
    }
}

impl<A: Appointments + 'static> EventCore<A> {
    /// The living calendar `id` (revision included), or `unknown-record`.
    async fn living_calendar(&self, id: ObjectId) -> Result<CalendarInfo, Refusal> {
        let all = self
            .appointments
            .calendars(Trash::Exclude)
            .await
            .map_err(|e| refusal_of(&e))?;
        all.into_iter().find(|c| c.id == id).ok_or_else(|| {
            refuse(
                "unknown-record",
                404,
                format!("no calendar {}", record_id(id)),
            )
        })
    }

    /// `calendar.rename`: the given fields are set, the others stay; an empty colour removes it, a title cannot be empty.
    pub(crate) async fn rename_calendar(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &CALENDAR_RENAME_ARGS)?;
        no_expect(c)?;
        self.writable()?;
        let id = named(c, got.get("id"))?;
        let mut patch = CalendarPatch::default();
        if let Some(t) = got.get("title") {
            let t = t.trim();
            if t.is_empty() {
                return Err(bad("title", "cannot be empty"));
            }
            patch.name = Some(t.to_owned());
        }
        if let Some(col) = got.get("color") {
            let col = col.trim();
            patch.color = Some((!col.is_empty()).then(|| col.to_owned()));
        }
        if patch == CalendarPatch::default() {
            return Err(bad("title", "nothing to change: give a title or a color"));
        }
        let old = self.living_calendar(id).await?;
        let made = self
            .appointments
            .update_calendar(id, old.revision, patch)
            .await
            .map_err(|e| refusal_of(&e))?;
        let mut done = Applied::default();
        done.record = record_id(made.id);
        "calendar-renamed".clone_into(&mut done.text);
        Ok(done)
    }

    /// `calendar.delete`: the calendar and its appointments into the trash; never the own calendar.
    pub(crate) async fn delete_calendar_cmd(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &CALENDAR_DELETE_ARGS)?;
        no_expect(c)?;
        self.writable()?;
        let id = named(c, got.get("id"))?;
        if id == self.calendar {
            return Err(refuse(
                "forbidden",
                403,
                "the own calendar cannot be deleted: new appointments go to it",
            ));
        }
        let old = self.living_calendar(id).await?;
        self.appointments
            .delete_calendar(id, old.revision)
            .await
            .map_err(|e| refusal_of(&e))?;
        let mut gone = Applied::default();
        "calendar-deleted".clone_into(&mut gone.text);
        Ok(gone)
    }
}
