//! The calendar commands of the module: `calendar.create` and `calendar.list`.
//!
//! Pattern: Command (one method per command over the port `Appointments`, as `commands.rs` and `reads.rs`) – a calendar of the
//! owner is made from a title and a colour, the calendars are read in pages with the trash filter of `event.list`. No calendar is
//! "the active one": which calendar a new appointment goes to is the parameter `calendar` of `event.create` (none = the own calendar).
//! The calendars are also a source: the form `rows@1.0.0` with the scope `calendars` (`calendar_page`), so a select and the dialog of
//! `calendar.create` can list and make them (`name`, `order`; `calendars?trash=only|include` for the trash).
//! Deviation: `FormSource.invoke` carries no list, so `calendar.list` answers the count of the page (`text`:
//! `calendar-list:<n>[:more]`) and, when another page follows, its cursor (`record`; empty at the end); the calendars themselves are
//! the `calendar` field of the bars.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_events::draft::{Appointments, ObjectId};
use fs_kernel_interfaces::module::{
    Applied, Invocation, Page, PageQuery, RecordView, Refusal, Value,
};

use crate::args::bad;
use crate::args_parts::collect;
use crate::calendar_edit::{COMMAND_CALENDAR_DELETE, COMMAND_CALENDAR_RENAME};
use crate::core::EventCore;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{PAGE_MAX, SCOPE_CALENDARS, refuse};
use crate::reads::{limit_of, trash_of};
use crate::rows::record_id;

/// `calendar.create`: a calendar of the owner (title, colour).
pub const COMMAND_CALENDAR_CREATE: &str = "calendar.create";
/// `calendar.list`: the calendars by trash filter, paged (read).
pub const COMMAND_CALENDAR_LIST: &str = "calendar.list";
/// The arguments `calendar.create` takes (the same list is in `catalog/commands.json`, a test holds them equal).
pub const CALENDAR_CREATE_ARGS: [&str; 2] = ["title", "color"];
/// The arguments `calendar.list` takes: the trash filter and paging.
pub const CALENDAR_LIST_ARGS: [&str; 3] = ["trash", "cursor", "limit"];

/// The trash filter the scope of the calendar rows names: `calendars`, or `calendars?trash=..`. Any other word is no scope of these
/// rows (a grammar error, the same for every reader): `unknown-scope` 404.
pub(crate) fn calendars_scope(scope: &str) -> Result<Option<String>, Refusal> {
    let (head, query) = scope.split_once('?').unwrap_or((scope, ""));
    let trash = form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == "trash")
        .map(|(_, v)| v.into_owned());
    if head != SCOPE_CALENDARS || (!query.is_empty() && trash.is_none()) {
        return Err(refuse(
            "unknown-scope",
            404,
            format!(
                "the rows of this module have the scope {SCOPE_CALENDARS:?} (and ?trash=), not {scope:?}"
            ),
        ));
    }
    Ok(trash)
}

impl<A: Appointments + 'static> EventCore<A> {
    /// `calendar.create`: a new own calendar of the owner, in the default zone; also on an empty store.
    pub(crate) async fn create_calendar(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &CALENDAR_CREATE_ARGS)?;
        if c.record.as_deref().is_some_and(|r| !r.is_empty()) {
            return Err(refuse(
                "bad-arguments",
                400,
                format!("{COMMAND_CALENDAR_CREATE} is about the set: `record` must be empty"),
            ));
        }
        no_expect(c)?;
        self.writable()?;
        let title = got.get("title").map_or("", |t| t.trim());
        if title.is_empty() {
            return Err(bad("title", "is missing or empty"));
        }
        let color = got.get("color").map(|c| c.trim()).filter(|c| !c.is_empty());
        let made = self
            .appointments
            .create_calendar(title, color, self.zone(), None)
            .await
            .map_err(|e| refusal_of(&e))?;
        let mut done = Applied::default();
        done.record = record_id(made.id);
        "calendar-created".clone_into(&mut done.text);
        Ok(done)
    }

    /// `calendar.list`: a page of the calendars; `cursor` is the place to start at (as the answer of the page before gave it).
    pub(crate) async fn list_calendars(&self, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &CALENDAR_LIST_ARGS)?;
        no_expect(c)?;
        let trash = trash_of(got.get("trash").map(String::as_str))?;
        let limit = limit_of(got.get("limit"))? as usize;
        let start = match got
            .get("cursor")
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
        {
            None => 0,
            Some(c) => c
                .parse::<usize>()
                .map_err(|_| bad("cursor", "is the cursor of a page before"))?,
        };
        let all = self
            .appointments
            .calendars(trash)
            .await
            .map_err(|e| refusal_of(&e))?;
        let shown = all.len().saturating_sub(start).min(limit);
        let next = start + shown;
        let mut done = Applied::default();
        if next < all.len() {
            done.record = next.to_string();
        }
        done.text = format!(
            "calendar-list:{shown}{}",
            if done.record.is_empty() { "" } else { ":more" }
        );
        Ok(done)
    }

    /// The form `rows@1.0.0`: the calendars as rows (`name`, `order` = the place in the list), paged by `q.cursor` (a number) and `q.limit`.
    pub(crate) async fn calendar_page(&self, q: &PageQuery) -> Result<Page, Refusal> {
        let trash = calendars_scope(&q.scope)?;
        let all = self
            .appointments
            .calendars(trash_of(trash.as_deref())?)
            .await
            .map_err(|e| refusal_of(&e))?;
        let start = match q.cursor.trim() {
            "" => 0,
            c => c
                .parse::<usize>()
                .map_err(|_| bad("cursor", "is the cursor of a page before"))?,
        };
        let size = (if q.limit == 0 {
            PAGE_MAX
        } else {
            q.limit.min(PAGE_MAX)
        }) as usize;
        let mut page = Page::default();
        page.records = all
            .iter()
            .enumerate()
            .skip(start)
            .take(size)
            .map(|(i, c)| {
                let mut r = RecordView::default();
                r.id = record_id(c.id);
                r.values = vec![
                    Value::new("name", &c.name),
                    Value::new("order", &(i + 1).to_string()),
                ];
                if !self.is_sample() {
                    r.may = vec![COMMAND_CALENDAR_RENAME.to_owned()];
                    if c.id != self.calendar {
                        r.may.push(COMMAND_CALENDAR_DELETE.to_owned());
                    }
                }
                r
            })
            .collect();
        if start + size < all.len() {
            page.next = (start + size).to_string();
        }
        page.total = Some(all.len() as u64);
        if !self.is_sample() {
            page.may = vec![COMMAND_CALENDAR_CREATE.to_owned()];
        }
        Ok(page)
    }

    /// The calendar exists and is not in the trash.
    pub(crate) async fn known_calendar(&self, id: ObjectId) -> Result<(), Refusal> {
        let living = self
            .appointments
            .calendars(fs_events::draft::Trash::Exclude)
            .await
            .map_err(|e| refusal_of(&e))?;
        if living.iter().any(|c| c.id == id) {
            return Ok(());
        }
        Err(refuse(
            "unknown-record",
            404,
            format!("no calendar {}", record_id(id)),
        ))
    }
}
